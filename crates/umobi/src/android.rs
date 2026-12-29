//! Android: Java owns the window, the keyboard and the permissions, and passes events on. Everything that is seen is drawn here.

use crate::Which;
use crate::device::{Device, Shared};
use crate::fingers::{Phase, Touch};
use crate::run::{Bell, Start, Tell, run};
use crate::screen::Ground;
use egui::{Key, Modifiers, pos2};
use jni_sys::{JNI_VERSION_1_6, JNIEnv, JNINativeMethod, jbyteArray, jclass, jfloat, jint, jlong, jmethodID, jobject};
use ndk::native_window::NativeWindow;
use raw_window_handle::{AndroidDisplayHandle, HasWindowHandle, RawDisplayHandle};
use std::ffi::{CString, c_char, c_void};
use std::sync::mpsc::{Sender, channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub use jni_sys::JavaVM;

#[derive(PartialEq)]
struct Window(NativeWindow);

impl Ground for Window {
    fn target(&self) -> wgpu::SurfaceTargetUnsafe {
        wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())), raw_window_handle: self.0.window_handle().expect("a window").as_raw() }
    }
}

/// Java's side: the machine it runs in, and its methods `want(byte[])` and `byte[] clip()`.
struct Java {
    vm: *mut JavaVM,
    class: jclass,
    want: jmethodID,
    clip: jmethodID,
}
unsafe impl Send for Java {}
unsafe impl Sync for Java {}

static JAVA: OnceLock<Java> = OnceLock::new();
static WHICH: OnceLock<fn() -> Which> = OnceLock::new();
/// There is one page in a process, however often its window comes and goes.
static PAGE: OnceLock<(Mutex<Sender<Tell<Window>>>, Arc<Shared>)> = OnceLock::new();

/// Seconds since the phone started without those that it slept: the clock of its touches.
fn now() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as f64 + t.tv_nsec as f64 / 1e9
}

pub fn log(text: &str) {
    unsafe extern "C" {
        fn __android_log_write(level: i32, tag: *const c_char, text: *const c_char) -> i32;
    }
    let text = CString::new(text.replace('\0', " ")).unwrap_or_default();
    unsafe { __android_log_write(4, c"UMOBI".as_ptr(), text.as_ptr()) };
}

impl Java {
    /// What calls Java from this thread.
    unsafe fn env(&self) -> Option<*mut JNIEnv> {
        let mut env: *mut JNIEnv = std::ptr::null_mut();
        let r = unsafe { ((**self.vm).AttachCurrentThreadAsDaemon.unwrap())(self.vm, &mut env as *mut _ as *mut *mut c_void, std::ptr::null_mut()) };
        (r == 0).then_some(env)
    }
}

/// Java has thrown something: it is written down and forgotten.
unsafe fn threw(env: *mut JNIEnv) -> bool {
    unsafe {
        let e = &**env;
        let yes = (e.ExceptionCheck.unwrap())(env) != 0;
        if yes {
            (e.ExceptionDescribe.unwrap())(env);
            (e.ExceptionClear.unwrap())(env);
        }
        yes
    }
}

/// The text in the clipboard.
fn clip() -> Option<String> {
    let j = JAVA.get()?;
    unsafe {
        let env = j.env()?;
        let e = &**env;
        let a = (e.CallStaticObjectMethodA.unwrap())(env, j.class, j.clip, std::ptr::null());
        if threw(env) || a.is_null() {
            return None;
        }
        let t = text(env, a);
        (e.DeleteLocalRef.unwrap())(env, a);
        Some(t)
    }
}

/// Asks Java for something: a word and what goes with it, with a line feed between them.
fn want(what: &str, with: &[u8]) {
    let Some(j) = JAVA.get() else { return };
    unsafe {
        let Some(env) = j.env() else { return };
        let e = &**env;
        let all: Vec<u8> = [what.as_bytes(), b"\n", with].concat();
        let a = (e.NewByteArray.unwrap())(env, all.len() as i32);
        (e.SetByteArrayRegion.unwrap())(env, a, 0, all.len() as i32, all.as_ptr() as *const i8);
        let args = [jni_sys::jvalue { l: a }];
        (e.CallStaticVoidMethodA.unwrap())(env, j.class, j.want, args.as_ptr());
        threw(env);
        (e.DeleteLocalRef.unwrap())(env, a);
    }
}

struct Droid;

impl Device for Droid {
    fn open(&self, what: &str) -> Result<(), String> {
        want("open", what.as_bytes());
        Ok(())
    }
    fn copy(&self, text: &str) {
        want("copy", text.as_bytes());
    }
    fn clip(&self) -> Option<String> {
        clip()
    }
    fn notify(&self, title: &str, text: &str) -> bool {
        want("notify", format!("{title}\n{text}").as_bytes());
        true
    }
    fn sound(&self, wav: Arc<[u8]>) {
        want("sound", &wav);
    }
    fn buzz(&self) {
        want("buzz", b"");
    }
    fn keyboard(&self, on: bool) {
        want("keyboard", if on { b"on" } else { b"off" });
    }
    fn around(&self, c: [u8; 3], light: bool) {
        want("around", format!("#{:02x}{:02x}{:02x}\n{light}", c[0], c[1], c[2]).as_bytes());
    }
    fn leave(&self) {
        want("leave", b"");
    }
    fn fails(&self, why: &str) {
        want("fails", why.as_bytes());
    }
}

unsafe fn text(env: *mut JNIEnv, a: jbyteArray) -> String {
    if a.is_null() {
        return String::new();
    }
    unsafe {
        let f = &**env;
        let n = (f.GetArrayLength.unwrap())(env, a);
        let mut v = vec![0u8; n as usize];
        (f.GetByteArrayRegion.unwrap())(env, a, 0, n, v.as_mut_ptr() as *mut i8);
        String::from_utf8_lossy(&v).into_owned()
    }
}

fn tell(t: Tell<Window>) {
    if let Some(p) = PAGE.get() {
        let _ = p.0.lock().unwrap().send(t);
    }
}

/// `folder`: the main one. `own`: the app's, or nothing if that is the main one. `how`: words for tests: "empty" keeps a folder empty that would be filled with made-up data.
unsafe extern "system" fn start(env: *mut JNIEnv, _: jclass, folder: jbyteArray, own: jbyteArray, how: jbyteArray) {
    let (folder, own, how) = unsafe { (text(env, folder), text(env, own), text(env, how)) };
    if PAGE.get().is_some() {
        return;
    }
    std::panic::set_hook(Box::new(|p| log(&format!("PANIC {p}"))));
    let (tx, rx) = channel();
    let shared: Arc<Shared> = Default::default();
    if PAGE.set((Mutex::new(tx.clone()), shared.clone())).is_err() {
        return;
    }
    let which = WHICH.get().expect("the app")();
    let run = move || {
        let root = std::path::PathBuf::from(&folder);
        #[cfg(feature = "demo")]
        if !how.split(' ').any(|w| w == "empty") && !root.join("umodo.json").exists() {
            if let Err(e) = umodo_demo::make(&root) {
                log(&format!("the made-up data: {e}"));
            }
        }
        #[cfg(not(feature = "demo"))]
        let _ = how;
        let own = Some(std::path::PathBuf::from(own)).filter(|o| !o.as_os_str().is_empty());
        run(Start { which, root, own, device: Arc::new(Droid), shared, bell: Bell::new(tx), rx, now, log });
    };
    // A page whose thread is gone would look as if it only didn't answer: the app ends, and Android says so.
    let run = move || {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).is_err() {
            std::process::abort();
        }
    };
    // Laying out deep pages needs more than a thread usually gets.
    let _ = std::thread::Builder::new().name("umobi-page".into()).stack_size(8 << 20).spawn(run);
}

unsafe extern "system" fn surface(env: *mut JNIEnv, _: jclass, s: jobject, w: jint, h: jint, scale: jfloat) {
    if let Some(window) = unsafe { NativeWindow::from_surface(env, s) } {
        tell(Tell::Surface { ground: Window(window), size: [w as u32, h as u32], scale });
    }
}

unsafe extern "system" fn gone(_: *mut JNIEnv, _: jclass) {
    let (tx, rx) = sync_channel(1);
    tell(Tell::Gone(tx));
    let _ = rx.recv_timeout(Duration::from_secs(2));
}

unsafe extern "system" fn touch(_: *mut JNIEnv, _: jclass, action: jint, finger: jint, x: jfloat, y: jfloat, at: jlong) {
    let phase = match action { 0 => Phase::Down, 1 => Phase::Up, 2 => Phase::Move, _ => Phase::Lost };
    tell(Tell::Touch(Touch { finger, phase, at: pos2(x, y), time: at as f64 / 1e9 }));
}

/// "text", "back", "pause", "light", "open", "copied", "key", and what goes with it.
unsafe extern "system" fn told(env: *mut JNIEnv, _: jclass, what: jbyteArray, with: jbyteArray) {
    let (what, with) = unsafe { (text(env, what), text(env, with)) };
    match what.as_str() {
        "text" => tell(Tell::Text(with)),
        "back" => tell(Tell::Back),
        "pause" => tell(Tell::Paused(with == "on")),
        "light" => tell(Tell::Light(with == "on")),
        "open" => {
            let (app, kind) = with.split_once('/').unwrap_or((&with, ""));
            tell(Tell::Open(app.into(), kind.into()));
        }
        "copied" => {
            if let Some(p) = PAGE.get() {
                p.1.others_copied();
            }
        }
        "key" => {
            // "Ctrl+Shift+A down", from a keyboard that is plugged in.
            let (keys, how) = with.rsplit_once(' ').unwrap_or((&with, "down"));
            let mut m = Modifiers::default();
            for k in keys.split('+') {
                match k {
                    "Ctrl" => (m.ctrl, m.command) = (true, true),
                    "Shift" => m.shift = true,
                    "Alt" => m.alt = true,
                    k => {
                        if let Some(key) = Key::from_name(k) {
                            tell(Tell::Key(key, how == "down", m));
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// When the library is loaded: tells Java's class what is behind its methods.
pub fn load(vm: *mut JavaVM, which: fn() -> Which) -> jint {
    let _ = WHICH.set(which);
    unsafe {
        let mut env: *mut JNIEnv = std::ptr::null_mut();
        if ((**vm).GetEnv.unwrap())(vm, &mut env as *mut _ as *mut *mut c_void, JNI_VERSION_1_6) != 0 {
            return -1;
        }
        let e = &**env;
        let class = (e.FindClass.unwrap())(env, c"app/umobi/RustView".as_ptr());
        if class.is_null() {
            return -1;
        }
        let method = |name: &std::ffi::CStr, signature: &std::ffi::CStr, f: *mut c_void| JNINativeMethod { name: name.as_ptr() as *mut c_char, signature: signature.as_ptr() as *mut c_char, fnPtr: f };
        let all = [
            method(c"start", c"([B[B[B)V", start as *mut c_void),
            method(c"surface", c"(Landroid/view/Surface;IIF)V", surface as *mut c_void),
            method(c"gone", c"()V", gone as *mut c_void),
            method(c"touch", c"(IIFFJ)V", touch as *mut c_void),
            method(c"told", c"([B[B)V", told as *mut c_void),
        ];
        if (e.RegisterNatives.unwrap())(env, class, all.as_ptr(), all.len() as jint) != 0 {
            return -1;
        }
        let want = (e.GetStaticMethodID.unwrap())(env, class, c"want".as_ptr(), c"([B)V".as_ptr());
        let clip = (e.GetStaticMethodID.unwrap())(env, class, c"clip".as_ptr(), c"()[B".as_ptr());
        if want.is_null() || clip.is_null() {
            return -1;
        }
        let class = (e.NewGlobalRef.unwrap())(env, class);
        let _ = JAVA.set(Java { vm, class, want, clip });
    }
    JNI_VERSION_1_6
}
