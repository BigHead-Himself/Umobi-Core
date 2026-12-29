//! Pictures of Umobi Core without a phone: `look <folder> [scene…]`. A scene is an app with an area and steps:
//! `explorer/contents;tap=Trip;hold=Notes;scroll=-300;cap=Alt;size=720x360;letters;write=hello`.

use egui::pos2;
use std::path::PathBuf;
use umobi::quiet::Quiet;
use umobi::umokey::Cap;

fn main() {
    let mut a = std::env::args().skip(1);
    let to = PathBuf::from(a.next().expect("a folder for the pictures"));
    std::fs::create_dir_all(&to).unwrap();
    let home = std::env::temp_dir().join(format!("umobi-look-{}", std::process::id()));
    umodo_demo::make(&home).unwrap();
    let mut q = Quiet::new(umobi_core::which(), &home, [360.0, 740.0], 2.0);
    q.settle();
    for (n, s) in a.enumerate() {
        let mut steps = s.split(';');
        let what = steps.next().unwrap_or("");
        let (app, kind) = what.split_once('/').unwrap_or((what, ""));
        q.resize([360.0, 740.0]);
        if !app.is_empty() {
            q.phone.open(app, kind);
        }
        q.settle();
        q.wait(0.6);
        for step in steps {
            let (k, v) = step.split_once('=').unwrap_or((step, ""));
            match k {
                "tap" => { q.tap(v); }
                "tapat" | "holdat" => {
                    let (x, y) = v.split_once(',').unwrap();
                    let p = pos2(x.parse().unwrap(), y.parse().unwrap());
                    if k == "tapat" { q.tap_at(p); } else { q.hold_at(p); }
                }
                "hold" => {
                    let p = q.find(v);
                    q.hold_at(p);
                }
                "scroll" => { q.drag(pos2(180.0, 420.0), pos2(180.0, 420.0 + v.parse::<f32>().unwrap())); q.wait(1.0); }
                "drag" => {
                    let l: Vec<f32> = v.split(',').map(|x| x.parse().unwrap()).collect();
                    q.drag(pos2(l[0], l[1]), pos2(l[2], l[3]));
                    q.wait(0.3);
                }
                "cap" => {
                    let c = match v { "Esc" => Cap::Esc, "Top" => Cap::Top, "Alt" => Cap::Alt, "Shift" => Cap::Shift, "Ctrl" => Cap::Ctrl, "Rm" => Cap::Rm, "Sc" => Cap::Sc, "More" => Cap::More, _ => panic!("{v}") };
                    let p = q.cap(c);
                    q.tap_at(p);
                }
                "write" => {
                    for c in v.chars() {
                        let p = q.cap(if c == ' ' { Cap::Space } else { Cap::Char(c) });
                        q.tap_at(p);
                    }
                }
                "size" => {
                    let (w, h) = v.split_once('x').unwrap();
                    q.resize([w.parse().unwrap(), h.parse().unwrap()]);
                    q.settle();
                }
                "wait" => { q.wait(v.parse().unwrap()); }
                "texts" => println!("{:?}", q.texts.iter().map(|t| &t.0).collect::<Vec<_>>()),
                _ => panic!("no step {k}"),
            }
        }
        q.frame(1.0 / 60.0, true);
        q.save(&to.join(format!("{n:02}-{}.png", what.replace('/', "-"))));
    }
    q.phone.core.end();
    let _ = std::fs::remove_dir_all(&home);
}
