//! Copying and pasting on a phone: with Ctrl on Umokey or on a keyboard that is plugged in, and what other apps have copied.

use egui::{Key, Modifiers};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use umobi::device::Device;
use umobi::quiet::Quiet;
use umobi::Which;

/// A phone on which another app has copied something, and that counts how often it is read.
#[derive(Default)]
struct Other(AtomicU32);
impl Device for Other {
    fn clip(&self) -> Option<String> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Some("elsewhere".into())
    }
}

fn ctrl(q: &mut Quiet, key: Key) {
    let m = Modifiers { ctrl: true, command: true, ..Default::default() };
    q.phone.key(key, true, m);
    q.phone.key(key, false, m);
    q.settle();
}

#[test]
fn text_is_copied_and_pasted() {
    let at = std::env::temp_dir().join(format!("umobi-copy-{}", std::process::id()));
    std::fs::create_dir_all(&at).unwrap();
    let device = Arc::new(Other::default());
    let mut q = Quiet::on(device.clone(), Which::dev(), &at, None, [360.0, 720.0], 1.0);
    q.settle();
    q.phone.shell.open_or_focus("launcher", "", "");
    q.settle();
    q.phone.shared.others_copied();
    q.settle();
    assert_eq!(device.0.load(Ordering::Relaxed), 0, "it is only read when it is wanted");
    q.tap("Search apps and areas");
    q.phone.text("twice");
    q.settle();
    ctrl(&mut q, Key::V);
    assert!(q.says("twiceelsewhere"), "{:?}", q.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
    ctrl(&mut q, Key::A);
    ctrl(&mut q, Key::X);
    assert!(!q.says("twice"));
    ctrl(&mut q, Key::V);
    ctrl(&mut q, Key::V);
    assert!(q.says("twiceelsewheretwiceelsewhere"), "{:?}", q.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
    assert_eq!(device.0.load(Ordering::Relaxed), 1, "and once");
    let _ = std::fs::remove_dir_all(&at);
}
