//! What the phone does for the core.

use bindcore::Code;
use egui::{Event, Key, Modifiers};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use umodo_core::sys::{Clip, Screen, Sys};

/// What only the system's own language can do: Java on Android, Swift on an iPhone.
pub trait Device: Send + Sync {
    /// A file, a folder or an address, with whatever shows it.
    fn open(&self, _what: &str) -> Result<(), String> {
        Err("There is nothing here that opens it".into())
    }
    fn copy(&self, _text: &str) {}
    /// The text that another app has copied. Only asked for when it is needed: the system tells its user who reads it.
    fn clip(&self) -> Option<String> {
        None
    }
    fn notify(&self, _title: &str, _text: &str) -> bool {
        false
    }
    fn sound(&self, _wav: Arc<[u8]>) {}
    fn buzz(&self) {}
    /// The phone's own keyboard, instead of Umokey's letters.
    fn keyboard(&self, _on: bool) {}
    /// The colors around the page: its background, and whether it is a light one.
    fn around(&self, _color: [u8; 3], _light: bool) {}
    /// The page has nothing that Back could close.
    fn leave(&self) {}
    /// There will be no page, and why.
    fn fails(&self, _why: &str) {}
}

/// Where nothing is there: for tests.
pub struct Nothing;
impl Device for Nothing {}

/// What is shared between the page and whoever asks the system for something.
#[derive(Default)]
pub struct Shared {
    /// Typed or pressed by hotkeys and doos.
    pub events: Mutex<Vec<Event>>,
    /// What was copied last, if that is known here.
    pub clip: Mutex<Option<String>>,
    pub copied: AtomicU64,
    /// In pixels: the size of the page, and where it was touched last.
    pub page: Mutex<([f32; 2], f32, [f32; 2])>,
    pub light: Mutex<Option<bool>>,
}

impl Shared {
    /// Another app has copied something.
    pub fn others_copied(&self) {
        *self.clip.lock().unwrap() = None;
        self.copied.fetch_add(1, Ordering::Relaxed);
    }
}

pub struct Body {
    pub device: Arc<dyn Device>,
    pub shared: Arc<Shared>,
    pub bell: Arc<dyn Fn() + Send + Sync>,
}

/// A key that the core sends, as the page gets it.
pub fn key_of(c: Code) -> Option<Key> {
    Key::from_name(&match c.name().as_str() {
        "Esc" => "Escape".to_string(),
        "`" => "Backtick".into(),
        n => n.to_string(),
    })
}

impl Sys for Body {
    fn open(&self, path: &str) -> Result<(), String> {
        self.device.open(path)
    }
    fn show(&self, path: &Path) -> Result<(), String> {
        self.device.open(&path.parent().unwrap_or(path).to_string_lossy())
    }
    fn keys(&self, keys: &[(Code, bool)]) {
        let mut mods = Modifiers::default();
        let mut out = vec![];
        for (c, down) in keys {
            match c.any_side() {
                Code::SHIFT => mods.shift = *down,
                Code::CTRL => (mods.ctrl, mods.command) = (*down, *down),
                Code::ALT => mods.alt = *down,
                _ => {
                    if let Some(key) = key_of(*c) {
                        out.push(Event::Key { key, physical_key: None, pressed: *down, repeat: false, modifiers: mods });
                    }
                    continue;
                }
            }
            out.push(Event::ModifiersChanged(mods));
        }
        self.shared.events.lock().unwrap().extend(out);
        (self.bell)();
    }
    fn types(&self, text: &str) {
        self.shared.events.lock().unwrap().push(Event::Text(text.into()));
        (self.bell)();
    }
    fn clip(&self) -> Option<Clip> {
        let known = self.shared.clip.lock().unwrap().clone();
        known.or_else(|| {
            let t = self.device.clip()?;
            *self.shared.clip.lock().unwrap() = Some(t.clone());
            Some(t)
        }).map(Clip::text)
    }
    fn copy(&self, c: &Clip) -> Result<(), String> {
        let Some(t) = &c.text else { return Err("Only text can be copied on a phone yet".into()) };
        *self.shared.clip.lock().unwrap() = Some(t.clone());
        self.shared.copied.fetch_add(1, Ordering::Relaxed);
        self.device.copy(t);
        Ok(())
    }
    fn copied(&self) -> u64 {
        self.shared.copied.load(Ordering::Relaxed)
    }
    fn mouse(&self) -> (i32, i32) {
        let at = self.shared.page.lock().unwrap().2;
        (at[0] as i32, at[1] as i32)
    }
    fn screen(&self, _: (i32, i32)) -> Screen {
        let p = *self.shared.page.lock().unwrap();
        let all = [0, 0, p.0[0] as i32, p.0[1] as i32];
        Screen { work: all, whole: all, scale: p.1 }
    }
    fn notify(&self, title: &str, text: &str) -> bool {
        self.device.notify(title, text)
    }
    fn sound(&self, wav: Arc<[u8]>) {
        self.device.sound(wav);
    }
    fn light(&self) -> Option<bool> {
        *self.shared.light.lock().unwrap()
    }
}
