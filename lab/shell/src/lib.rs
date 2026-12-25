//! The Rust half of the lab's app. The Java half (`RustView`) owns the window, the keyboard and the
//! system's permissions, and passes events on; everything that is seen is drawn here, on a thread of its own.

mod pages;
mod screen;

use jni_sys::{JNIEnv, jbyteArray, jclass, jfloat, jint, jlong, jobject};
use ndk::native_window::NativeWindow;
use pages::Pages;
use screen::Screen;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::time::Duration;

enum Msg {
    Surface { window: NativeWindow, size: [u32; 2], scale: f32 },
    /// The window's surface goes away: answer when it is no longer used.
    Gone(SyncSender<()>),
    /// Android's action (0 down, 1 up, 2 move, 3 taken away), the finger, where, and when it happened (ns since the phone started).
    Touch { action: i32, finger: i32, pos: [f32; 2], at: i64 },
    Text(String),
    Delete(i32),
    Paused(bool),
    /// How many pixels at the bottom the keyboard covers.
    Covered(u32),
    End,
}

/// Nanoseconds since the phone started without the time it slept: the clock of Android's events.
fn now() -> i64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as i64 * 1_000_000_000 + t.tv_nsec as i64
}

pub fn log(text: &str) {
    let (tag, text) = (c"UMOBI".as_ptr(), std::ffi::CString::new(text).unwrap_or_default());
    unsafe extern "C" {
        fn __android_log_write(level: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
    }
    unsafe { __android_log_write(4, tag, text.as_ptr()) };
}

struct Stats {
    /// Between two pictures, making one, and from a touch until its picture was handed over (ms).
    gaps: Vec<f64>,
    work: Vec<f64>,
    touch: Vec<f64>,
    last: i64,
}

fn line(name: &str, v: &mut Vec<f64>) -> String {
    if v.is_empty() {
        return String::new();
    }
    v.sort_by(f64::total_cmp);
    let s = format!(" {name} {:.1}/{:.1}/{:.1}", v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]);
    v.clear();
    s
}

struct Handle {
    tx: Sender<Msg>,
    pictures: Arc<AtomicU32>,
}

fn run(rx: Receiver<Msg>, page: String, backend: String, started: i64, pictures: Arc<AtomicU32>) {
    let since = |t: i64| (now() - t) as f64 / 1e6;
    log(&format!("rust thread runs {:.0} ms after the process started", since(started)));
    let mut pages = Pages::new(&page);
    log(&format!("page made at {:.0} ms", since(started)));
    let ctx = egui::Context::default();
    let mut screen: Option<Screen> = None;
    let (mut scale, mut paused, mut first, mut covered) = (1.0f32, false, true, 0);
    // "late": as most programs do it, the input first and then the wait for a free buffer.
    let late = backend.ends_with("late");
    let mut stats = Stats { gaps: vec![], work: vec![], touch: vec![], last: 0 };
    let mut again = Duration::MAX;
    let mut fingers: Vec<i32> = Vec::new();
    loop {
        let mut next = if !screen.as_ref().is_some_and(Screen::visible) || paused { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(again.min(Duration::from_secs(3600))) };
        // The wait for a free buffer comes before the input is read, so that the picture has the newest input.
        if let (false, false, Some(s)) = (late, paused, &mut screen) {
            if !matches!(next, Ok(Msg::Gone(_) | Msg::Surface { .. } | Msg::Paused(_) | Msg::End)) {
                s.acquire();
            }
        }
        let mut events = Vec::new();
        let mut touched = None;
        let mut draw = matches!(next, Err(RecvTimeoutError::Timeout));
        loop {
            match next {
                Ok(m) => {
                    draw = true;
                    match m {
                        Msg::Surface { window, size, scale: s } => {
                            scale = s;
                            match &mut screen {
                                Some(have) if have.same(&window) => have.resize(size),
                                Some(have) => {
                                    let t = now();
                                    have.attach(window, size);
                                    first = true;
                                    log(&format!("window back in {:.1} ms, at {:.0} ms", since(t), since(started)));
                                }
                                _ => {
                                    let t = now();
                                    let made = Screen::new(window, size, &backend);
                                    log(&format!("{} ready in {:.0} ms, at {:.0} ms", made.name, since(t), since(started)));
                                    screen = Some(made);
                                }
                            }
                        }
                        Msg::Gone(done) => {
                            if let Some(s) = &mut screen {
                                s.gone();
                            }
                            let _ = done.send(());
                        }
                        Msg::Touch { action, finger, pos, at } => {
                            touched = Some(at);
                            let pos = egui::pos2(pos[0] / scale, pos[1] / scale);
                            let phase = [egui::TouchPhase::Start, egui::TouchPhase::End, egui::TouchPhase::Move, egui::TouchPhase::Cancel][action.clamp(0, 3) as usize];
                            events.push(egui::Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(finger as u64), phase, pos, force: None });
                            // The first finger is the pointer too.
                            if action == 0 {
                                fingers.push(finger);
                            }
                            if fingers.first() == Some(&finger) {
                                let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                                events.push(egui::Event::PointerMoved(pos));
                                match action {
                                    0 => events.push(button(true)),
                                    1 => events.extend([button(false), egui::Event::PointerGone]),
                                    3 => events.push(egui::Event::PointerGone),
                                    _ => {}
                                }
                            }
                            if action == 1 || action == 3 {
                                fingers.retain(|f| *f != finger);
                            }
                        }
                        Msg::Text(s) => {
                            log(&format!("typed {s:?}"));
                            events.push(egui::Event::Text(s));
                        }
                        Msg::Delete(n) => {
                            log(&format!("deletes {n}"));
                            let key = |pressed| egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
                            events.extend((0..n).flat_map(|_| [key(true), key(false)]));
                        }
                        Msg::Paused(p) => paused = p,
                        Msg::Covered(n) => covered = n,
                        Msg::End => return,
                    }
                    next = rx.try_recv().map_err(|_| RecvTimeoutError::Timeout);
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        let Some(s) = &mut screen else { continue };
        if paused || !draw || !s.visible() {
            continue;
        }
        let t = now();
        let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(s.size[0] as f32 / scale, (s.size[1].saturating_sub(covered)) as f32 / scale))), time: Some(t as f64 / 1e9), events, focused: true, ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let out = ctx.run_ui(raw, |ui| pages.ui(ui));
        again = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        let work = s.draw(&ctx, out, scale, || (now() - t) as f64 / 1e6);
        pictures.fetch_add(1, Ordering::Relaxed);
        if first {
            first = false;
            log(&format!("first picture handed over at {:.0} ms", since(started)));
        }
        if stats.last != 0 && t - stats.last < 200_000_000 {
            stats.gaps.push((t - stats.last) as f64 / 1e6);
        }
        stats.last = t;
        stats.work.push(work);
        if let Some(at) = touched {
            stats.touch.push(since(at));
        }
        if stats.work.len() >= 120 {
            log(&format!("120 pictures, ms (median/95 of 100/most):{}{}{}", line("between", &mut stats.gaps), line("work", &mut stats.work), line("touch to picture", &mut stats.touch)));
        }
    }
}

unsafe fn string(env: *mut JNIEnv, a: jbyteArray) -> String {
    unsafe {
        let f = &**env;
        let n = (f.GetArrayLength.unwrap())(env, a);
        let mut v = vec![0u8; n as usize];
        (f.GetByteArrayRegion.unwrap())(env, a, 0, n, v.as_mut_ptr() as *mut i8);
        String::from_utf8_lossy(&v).into_owned()
    }
}

fn send(to: jlong, m: Msg) {
    let _ = unsafe { &*(to as *const Handle) }.tx.send(m);
}

#[unsafe(no_mangle)]
unsafe extern "system" fn Java_app_umobi_lab_RustView_start(env: *mut JNIEnv, _: jclass, page: jbyteArray, backend: jbyteArray, process_started: jlong) -> jlong {
    std::panic::set_hook(Box::new(|p| log(&format!("PANIC {p}"))));
    let (page, backend) = unsafe { (string(env, page), string(env, backend)) };
    let (tx, rx) = channel();
    let pictures = Arc::new(AtomicU32::new(0));
    let count = pictures.clone();
    std::thread::Builder::new().name("umobi-draw".into()).spawn(move || run(rx, page, backend, process_started, count)).expect("a thread");
    Box::into_raw(Box::new(Handle { tx, pictures })) as jlong
}

#[unsafe(no_mangle)]
unsafe extern "system" fn Java_app_umobi_lab_RustView_surface(env: *mut JNIEnv, _: jclass, to: jlong, surface: jobject, w: jint, h: jint, scale: jfloat) {
    if let Some(window) = unsafe { NativeWindow::from_surface(env, surface) } {
        send(to, Msg::Surface { window, size: [w as u32, h as u32], scale });
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_gone(_: *mut JNIEnv, _: jclass, to: jlong) {
    let (tx, rx) = sync_channel(1);
    send(to, Msg::Gone(tx));
    let _ = rx.recv_timeout(Duration::from_secs(2));
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_touch(_: *mut JNIEnv, _: jclass, to: jlong, action: jint, finger: jint, x: jfloat, y: jfloat, at: jlong) {
    send(to, Msg::Touch { action, finger, pos: [x, y], at });
}

#[unsafe(no_mangle)]
unsafe extern "system" fn Java_app_umobi_lab_RustView_text(env: *mut JNIEnv, _: jclass, to: jlong, text: jbyteArray) {
    send(to, Msg::Text(unsafe { string(env, text) }));
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_delete(_: *mut JNIEnv, _: jclass, to: jlong, n: jint) {
    send(to, Msg::Delete(n));
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_paused(_: *mut JNIEnv, _: jclass, to: jlong, paused: jint) {
    send(to, Msg::Paused(paused != 0));
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_covered(_: *mut JNIEnv, _: jclass, to: jlong, bottom: jint) {
    send(to, Msg::Covered(bottom.max(0) as u32));
}

#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_end(_: *mut JNIEnv, _: jclass, to: jlong) {
    send(to, Msg::End);
    drop(unsafe { Box::from_raw(to as *mut Handle) });
}

/// How many pictures were handed over so far.
#[unsafe(no_mangle)]
extern "system" fn Java_app_umobi_lab_RustView_pictures(_: *mut JNIEnv, _: jclass, to: jlong) -> jint {
    unsafe { &*(to as *const Handle) }.pictures.load(Ordering::Relaxed) as jint
}

/// umodo-shell's library brings eframe along, whose Android glue wants this start function. Nothing calls it here.
#[unsafe(no_mangle)]
extern "C" fn android_main(_: *mut std::ffi::c_void) {}
