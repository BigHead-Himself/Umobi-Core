//! iPhones and iPads: Swift owns the view, the keyboard and the permissions, and passes events on through these C functions
//! (ios/umobi.h). Everything that is seen is drawn here.

use crate::Which;
use crate::device::{Device, Shared};
use crate::fingers::{Phase, Touch};
use crate::run::{Bell, Start, Tell, run};
use crate::screen::Ground;
use egui::{Key, Modifiers, pos2};
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::mpsc::{Sender, channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// A CAMetalLayer. The view that it belongs to lives as long as the app.
#[derive(PartialEq)]
struct Layer(*mut c_void);
unsafe impl Send for Layer {}

impl Ground for Layer {
    fn target(&self) -> wgpu::SurfaceTargetUnsafe {
        wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(self.0)
    }
}

/// Swift's side: does what a word asks for, with the bytes that go with it. Called from any thread.
pub type Want = extern "C" fn(what: *const c_char, with: *const u8, length: usize);

static WANT: OnceLock<Want> = OnceLock::new();
/// Where the text of the clipboard comes, once Swift has read it.
static READ: Mutex<Option<Sender<String>>> = Mutex::new(None);
static PAGE: OnceLock<(Mutex<Sender<Tell<Layer>>>, Arc<Shared>)> = OnceLock::new();

/// Seconds since the phone started without those that it slept: the clock of its touches.
fn now() -> f64 {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: u32) -> u64;
    }
    const CLOCK_UPTIME_RAW: u32 = 8;
    unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) as f64 / 1e9 }
}

fn log(text: &str) {
    want("log", text.as_bytes());
}

fn want(what: &str, with: &[u8]) {
    if let (Some(f), Ok(w)) = (WANT.get(), CString::new(what)) {
        f(w.as_ptr(), with.as_ptr(), with.len());
    }
}

struct Phone;

impl Device for Phone {
    fn open(&self, what: &str) -> Result<(), String> {
        want("open", what.as_bytes());
        Ok(())
    }
    fn copy(&self, text: &str) {
        want("copy", text.as_bytes());
    }
    fn clip(&self) -> Option<String> {
        let (tx, rx) = channel();
        *READ.lock().unwrap() = Some(tx);
        want("clip", b"");
        // The system may ask the user whether the app is allowed to read it.
        rx.recv_timeout(Duration::from_secs(20)).ok().filter(|t| !t.is_empty())
    }
    fn fails(&self, why: &str) {
        want("fails", why.as_bytes());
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
}

unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn tell(t: Tell<Layer>) {
    if let Some(p) = PAGE.get() {
        let _ = p.0.lock().unwrap().send(t);
    }
}

/// `folder`: the main one. `own`: the app's, or nothing if that is the main one.
pub fn start(which: fn() -> Which, folder: *const c_char, own: *const c_char, wants: Want) {
    let (folder, own) = unsafe { (text(folder), text(own)) };
    let own = Some(std::path::PathBuf::from(own)).filter(|o| !o.as_os_str().is_empty());
    let _ = WANT.set(wants);
    let (tx, rx) = channel();
    let shared: Arc<Shared> = Default::default();
    if PAGE.set((Mutex::new(tx.clone()), shared.clone())).is_err() {
        return;
    }
    std::panic::set_hook(Box::new(|p| log(&format!("PANIC {p}"))));
    let run = move || run(Start { which: which(), root: folder.into(), own, device: Arc::new(Phone), shared, bell: Bell::new(tx), rx, now, log });
    // Laying out deep pages needs more than a thread usually gets.
    let _ = std::thread::Builder::new().name("umobi-page".into()).stack_size(8 << 20).spawn(run);
}

/// The view has another size, or comes into sight again. In pixels, and how many of them are a point.
#[unsafe(no_mangle)]
pub extern "C" fn umobi_surface(layer: *mut c_void, width: u32, height: u32, scale: f32) {
    tell(Tell::Surface { ground: Layer(layer), size: [width, height], scale });
}

/// The app goes to the background, where nothing may be drawn: returns when that is over.
#[unsafe(no_mangle)]
pub extern "C" fn umobi_gone() {
    let (tx, rx) = sync_channel(1);
    tell(Tell::Gone(tx));
    let _ = rx.recv_timeout(Duration::from_secs(2));
}

/// `phase`: 0 down, 1 up, 2 moved, 3 taken away. In pixels; `at` is the touch's timestamp.
#[unsafe(no_mangle)]
pub extern "C" fn umobi_touch(phase: i32, finger: i32, x: f32, y: f32, at: f64) {
    let phase = match phase { 0 => Phase::Down, 1 => Phase::Up, 2 => Phase::Move, _ => Phase::Lost };
    tell(Tell::Touch(Touch { finger, phase, at: pos2(x, y), time: at }));
}

/// "text", "backspace", "enter", "pause", "light", "open", "copied", "clip", and what goes with it.
#[unsafe(no_mangle)]
pub extern "C" fn umobi_told(what: *const c_char, with: *const c_char) {
    let (what, with) = unsafe { (text(what), text(with)) };
    let press = |k: Key| {
        tell(Tell::Key(k, true, Modifiers::default()));
        tell(Tell::Key(k, false, Modifiers::default()));
    };
    match what.as_str() {
        "text" => tell(Tell::Text(with)),
        "backspace" => press(Key::Backspace),
        "enter" => press(Key::Enter),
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
        "clip" => {
            if let Some(tx) = READ.lock().unwrap().take() {
                let _ = tx.send(with);
            }
        }
        _ => {}
    }
}
