//! Jumping and diving with a finger while another one holds the button of the key: down to jump, up to dive.

use egui::{Pos2, pos2};
use umobi::fingers::Phase;
use umobi::quiet::Quiet;
use umobi::umokey::Cap;
use umobi::Which;

/// Moves a finger over the page while another one holds a button.
fn drag(q: &mut Quiet, held: Cap, from: Pos2, to: Pos2) {
    let button = q.cap(held);
    q.finger(0, Phase::Down, button);
    q.finger(1, Phase::Down, from);
    for i in 1..=12 {
        q.finger(1, Phase::Move, from + (to - from) * (i as f32 / 12.0));
    }
    q.finger(1, Phase::Up, to);
    q.finger(0, Phase::Up, button);
    for _ in 0..60 {
        q.settle();
        if q.phone.shell.fly.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    q.settle();
}

fn now(q: &Quiet) -> (u64, String) {
    let k = q.phone.shell.window(q.phone.shell.front).unwrap().now();
    let t = k.inner.values().next().unwrap().now();
    (t.area, t.app.clone())
}

/// Pictures for whoever wants to look: where UMODO_LOOK says.
fn look(q: &Quiet, name: &str) {
    if let Ok(p) = std::env::var("UMODO_LOOK") {
        q.save(std::path::Path::new(&format!("{p}/{name}.png")));
    }
}

#[test]
fn a_finger_jumps_and_dives() {
    let at = std::env::temp_dir().join(format!("umobi-jump-{}", std::process::id()));
    std::fs::create_dir_all(at.join("your-stuff/Papers")).unwrap();
    for n in 0..40 {
        std::fs::write(at.join(format!("your-stuff/Papers/f{n:02}.txt")), "x").unwrap();
    }
    let mut q = Quiet::new(Which::dev(), &at, [360.0, 760.0], 1.0);
    // Only this folder, not all disks of whoever runs this.
    q.phone.core.settings.set("explorer", "folders", Some("{umodo}/your-stuff".into())).unwrap();
    q.settle();
    let state = serde_json::json!({ "path": at.join("your-stuff/Papers"), "seek": { "umodo": "seek/1", "view": { "as": "list" } } });
    let front = q.phone.shell.window(q.phone.shell.front).and_then(|w| w.now().inner.values().next().map(|i| i.now().area));
    q.phone.shell.open("explorer", "contents", umodo_sdk::How::Here, front, state);
    for _ in 0..200 {
        q.settle();
        if q.says("f03.txt") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    look(&q, "umobi-jump-0");
    assert!(q.says("f03.txt"), "{:?}", q.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
    let (area, app) = now(&q);
    assert_eq!(app, "explorer");
    drag(&mut q, Cap::Top, pos2(200.0, 200.0), pos2(120.0, 480.0));
    assert_eq!(now(&q).1, "idex", "it has jumped to a page");
    look(&q, "umobi-jump-1");
    assert!(q.says("f03.txt"), "{:?}", q.texts);
    assert!(q.phone.shell.guests.values().any(|g| g.area == area));
    let on = q.phone.shell.guests.values().find(|g| g.area == area).unwrap().rect;
    let from = pos2(on.center().x, on.max.y.min(560.0) - 20.0);
    drag(&mut q, Cap::Top, from, from - egui::vec2(0.0, 320.0));
    assert_eq!(now(&q), (area, "explorer".into()));
    // To a canvas with the right button on, all of the app.
    let rm = q.cap(Cap::Rm);
    q.tap_at(rm);
    drag(&mut q, Cap::Esc, pos2(200.0, 200.0), pos2(120.0, 480.0));
    let k = q.phone.shell.window(q.phone.shell.front).unwrap().now();
    assert_eq!(k.inner.values().next().unwrap().now().kind, "canvas");
    look(&q, "umobi-jump-2");
    let _ = std::fs::remove_dir_all(&at);
}
