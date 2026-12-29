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
    let mut phone = match Phone::new(which, root, own, device, shared, ring) {
        Ok(p) => p,
        Err(e) => return log(&format!("it can't start: {e}")),
    };
    log(&format!("the core is there after {:.0} ms", (now() - began) * 1000.0));
    let mut screen: Option<Screen<G>> = None;
    let (mut scale, mut paused, mut first) = (1.0f32, false, true);
    let mut next = f64::INFINITY;
    loop {
        let visible = screen.as_ref().is_some_and(Screen::visible) && !paused;
        // Out of sight, only what other threads want is done now and then.
        let wait = if visible { next.clamp(0.0, 3600.0) } else { 1.0 };
        let mut told = rx.recv_timeout(Duration::from_secs_f64(wait));
        if visible && !matches!(told, Ok(Tell::Gone(_) | Tell::Surface { .. } | Tell::Paused(_))) {
            screen.as_mut().unwrap().acquire();
        }
        loop {
            match told {
                Ok(Tell::Surface { ground, size, scale: s }) => {
                    scale = s;
                    let r = match &mut screen {
                        Some(have) if have.ground() == Some(&ground) => {
                            have.resize(size);
                            Ok(())
                        }
                        Some(have) => have.attach(ground, size),
                        None => Screen::new(ground, size).map(|made| {
                            log(&format!("{} after {:.0} ms", made.name, (now() - began) * 1000.0));
                            screen = Some(made);
                        }),
                    };
                    if let Err(e) = r {
                        log(&format!("no surface: {e}"));
                    }
                    phone.resize(size, scale);
                }
                Ok(Tell::Gone(done)) => {
                    if let Some(s) = &mut screen {
                        s.gone();
                    }
                    let _ = done.send(());
                }
                Ok(Tell::Touch(t)) => phone.touch(Touch { at: t.at / scale, ..t }),
                Ok(Tell::Text(t)) => phone.text(&t),
                Ok(Tell::Key(k, down, m)) => phone.key(k, down, m),
                Ok(Tell::Back) => phone.back(now()),
                Ok(Tell::Paused(p)) => {
                    paused = p;
                    if p {
                        phone.save();
                    }
                }
                Ok(Tell::Light(l)) => {
                    *light.light.lock().unwrap() = Some(l);
                    let look = umodo_core::services::look(&phone.core);
                    phone.shell.look(look);
                }
                Ok(Tell::Open(app, kind)) => phone.open(&app, &kind),
                Ok(Tell::Bell) => bell.rung.store(false, Ordering::Release),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
            told = rx.try_recv().map_err(|_| RecvTimeoutError::Timeout);
        }
        let Some(s) = screen.as_mut().filter(|s| s.visible() && !paused) else { continue };
        let (out, again) = phone.frame(now());
        next = again;
        s.draw(&phone.ctx, out, scale);
        if first {
            first = false;
            log(&format!("the first picture is there after {:.0} ms", (now() - began) * 1000.0));
        }
    }
}
