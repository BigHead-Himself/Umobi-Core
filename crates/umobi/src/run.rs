//! The page's own thread: it takes what the system tells, and draws when there is something to draw.

use crate::fingers::Touch;
use crate::screen::{Ground, Screen};
use crate::{Phone, device::Device, device::Shared};
use egui::{Key, Modifiers};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub enum Tell<G> {
    Surface { ground: G, size: [u32; 2], scale: f32 },
    /// The surface goes away: answer when it is no longer used.
    Gone(SyncSender<()>),
    /// In pixels.
    Touch(Touch),
    Text(String),
    Key(Key, bool, Modifiers),
    Back,
    Paused(bool),
    Light(bool),
    /// An app and an area of it, from a link.
    Open(String, String),
    /// Something of the page has changed.
    Bell,
}

/// Without the windows that have gone again since they were told of, while something else took long: there is nothing to draw on.
fn still_there<G>(told: Vec<Tell<G>>) -> Vec<Tell<G>> {
    let gone = told.iter().rposition(|t| matches!(t, Tell::Gone(_)));
    told.into_iter().enumerate().filter(|(n, t)| !matches!(t, Tell::Surface { .. }) || gone.is_none_or(|g| *n > g)).map(|(_, t)| t).collect()
}

/// The system may also take a window away while its surface is being made, and wgpu panics then.
fn calm<T>(make: impl FnOnce() -> Result<T, String>) -> Option<Result<T, String>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)).ok()
}

/// Says that a picture is wanted, once until it is drawn.
pub struct Bell<G> {
    to: Arc<Mutex<Sender<Tell<G>>>>,
    rung: Arc<AtomicBool>,
}

impl<G> Clone for Bell<G> {
    fn clone(&self) -> Bell<G> {
        Bell { to: self.to.clone(), rung: self.rung.clone() }
    }
}

impl<G> Bell<G> {
    pub fn new(to: Sender<Tell<G>>) -> Bell<G> {
        Bell { to: Arc::new(Mutex::new(to)), rung: Default::default() }
    }
    pub fn ring(&self) {
        if !self.rung.swap(true, Ordering::AcqRel) {
            let _ = self.to.lock().unwrap().send(Tell::Bell);
        }
    }
}

pub struct Start<G: Ground> {
    pub which: crate::Which,
    pub root: PathBuf,
    /// The app's own folder, if the main one is shared.
    pub own: Option<PathBuf>,
    pub device: Arc<dyn Device>,
    pub shared: Arc<Shared>,
    pub bell: Bell<G>,
    pub rx: Receiver<Tell<G>>,
    /// Seconds on the clock that touches have.
    pub now: fn() -> f64,
    pub log: fn(&str),
}

pub fn run<G: Ground + PartialEq + Send + 'static>(s: Start<G>) {
    let Start { which, root, own, device, shared, bell, rx, now, log } = s;
    let began = now();
    let ring = { let b = bell.clone(); Arc::new(move || b.ring()) };
    let light = shared.clone();
    let fails = { let d = device.clone(); move |why: String| { log(&why); d.fails(&why); } };
    let mut phone = match Phone::new(which, root, own, device, shared, ring) {
        Ok(p) => p,
        Err(e) => return fails(format!("It can't start: {e}")),
    };
    log(&format!("the core is there after {:.0} ms", (now() - began) * 1000.0));
    let mut screen: Option<Screen<G>> = None;
    let (mut scale, mut paused, mut first) = (1.0f32, false, true);
    let mut next = f64::INFINITY;
    let mut since = now();
    loop {
        let visible = screen.as_ref().is_some_and(Screen::visible) && !paused;
        // Out of sight, only what other threads want is done now and then. A page that has just come into sight is drawn
        // every second for a while: whatever got lost while everything started at once is there then.
        let wait = if !visible { 1.0 } else { next.clamp(0.0, if now() - since < 20.0 { 1.0 } else { 3600.0 }) };
        let mut told = match rx.recv_timeout(Duration::from_secs_f64(wait)) {
            Ok(t) => vec![t],
            Err(RecvTimeoutError::Timeout) => vec![],
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if visible && !matches!(told.first(), Some(Tell::Gone(_) | Tell::Surface { .. } | Tell::Paused(_))) {
            screen.as_mut().unwrap().acquire();
        }
        loop {
            told.extend(rx.try_iter());
            if told.is_empty() {
                break;
            }
            for t in still_there(std::mem::take(&mut told)) {
                match t {
                    Tell::Surface { ground, size, scale: s } => {
                        (scale, since) = (s, now());
                        let made = match &mut screen {
                            Some(have) if have.ground() == Some(&ground) => {
                                have.resize(size);
                                Some(Ok(()))
                            }
                            Some(have) => calm(|| have.attach(ground, size)),
                            None => calm(|| Screen::new(ground, size)).map(|r| {
                                r.map(|made| {
                                    log(&format!("{} after {:.0} ms", made.name, (now() - began) * 1000.0));
                                    screen = Some(made);
                                })
                            }),
                        };
                        match made {
                            Some(Ok(())) => {}
                            Some(Err(e)) => fails(format!("It can't draw here: {e}")),
                            // The next window comes when the page is in sight again.
                            None => log("the window went away before there was a surface"),
                        }
                        phone.resize(size, scale);
                    }
                    Tell::Gone(done) => {
                        if let Some(s) = &mut screen {
                            s.gone();
                        }
                        let _ = done.send(());
                    }
                    Tell::Touch(t) => phone.touch(Touch { at: t.at / scale, ..t }),
                    Tell::Text(t) => phone.text(&t),
                    Tell::Key(k, down, m) => phone.key(k, down, m),
                    Tell::Back => phone.back(now()),
                    Tell::Paused(p) => {
                        paused = p;
                        if p {
                            phone.save();
                        }
                    }
                    Tell::Light(l) => {
                        *light.light.lock().unwrap() = Some(l);
                        let look = umodo_core::services::look(&phone.core);
                        phone.shell.look(look);
                    }
                    Tell::Open(app, kind) => phone.open(&app, &kind),
                    // A swap: what an app said before it rang is there for the picture that follows.
                    Tell::Bell => _ = bell.rung.swap(false, Ordering::AcqRel),
                }
            }
        }
        let Some(s) = screen.as_mut().filter(|s| s.visible() && !paused) else { continue };
        let (out, again) = phone.frame(now());
        next = again;
        if !s.draw(&phone.ctx, out, scale) {
            next = next.min(0.05);
            log("a picture is drawn again");
        } else if first {
            first = false;
            log(&format!("the first picture is there after {:.0} ms", (now() - began) * 1000.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(told: Vec<Tell<u8>>) -> String {
        still_there(told).iter().map(|t| match t { Tell::Surface { ground, .. } => ground.to_string(), Tell::Gone(_) => "gone".into(), Tell::Back => "back".into(), _ => "?".into() }).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn windows_that_have_gone_are_not_drawn_on() {
        let window = |ground| Tell::Surface { ground, size: [1, 1], scale: 1.0 };
        let gone = || Tell::Gone(std::sync::mpsc::sync_channel(1).0);
        assert_eq!(left(vec![window(1), Tell::Back]), "1 back");
        assert_eq!(left(vec![window(1), Tell::Back, gone()]), "back gone");
        assert_eq!(left(vec![window(1), gone(), window(2), window(2)]), "gone 2 2");
        assert_eq!(calm(|| Ok(1)), Some(Ok(1)));
        assert_eq!(calm(|| -> Result<(), String> { panic!("no such window: this line belongs to the test") }), None);
    }
}
