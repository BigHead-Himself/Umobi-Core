//! Draws the icons that the Umobi apps have on a phone: `icons <folder>`.

use egui::{CornerRadius, Mesh, Pos2, Rect, Shape, pos2, vec2};
use metalcore::render::Stage;

fn main() {
    let to = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let which = umobi_core::which();
    let mut all: Vec<(String, String, f32)> = which.apps.iter().map(|m| m().manifest()).map(|m| (m.name.clone(), m.icon.clone(), m.hue)).collect();
    all.retain(|a| ["tracker", "calendar", "training", "mofoods", "drawdoo", "mindoo"].contains(&a.0.as_str()));
    all.extend([("core".into(), String::new(), 160.0), ("dev".into(), "blocks".into(), 280.0)]);
    for (name, icon, hue) in all {
        let mut logo = None;
        let mut s = Stage::new(192.0, 192.0);
        s.back = egui::Color32::TRANSPARENT;
        s.settle(|ui| {
            let t = metalcore::Theme::of(ui.ctx());
            let p = ui.painter();
            let r = Rect::from_min_size(Pos2::ZERO, vec2(192.0, 192.0)).shrink(8.0);
            let (hi, lo) = (metalcore::theme::mix(t.c.bg, t.hue(hue), 0.62), metalcore::theme::mix(t.c.bg, t.hue(hue), 0.22));
            // From the hue at the top to nearly the background below. The logo has a shape of its own.
            for i in (0..176).filter(|_| !icon.is_empty()) {
                let y = r.min.y + i as f32;
                p.with_clip_rect(Rect::from_min_max(pos2(r.min.x, y), pos2(r.max.x, y + 1.0))).rect_filled(r, CornerRadius::same(42), metalcore::theme::mix(hi, lo, i as f32 / 176.0));
            }
            if icon.is_empty() {
                // Kept until the picture is made.
                let logo = logo.get_or_insert_with(|| ui.ctx().load_texture("logo", metalcore::logo(176), Default::default()));
                let mut m = Mesh::with_texture(logo.id());
                m.add_rect_with_uv(r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), egui::Color32::WHITE);
                p.add(Shape::mesh(m));
            } else {
                metalcore::icons::paint(p, r.center(), &icon, 104.0, egui::Color32::WHITE);
            }
        });
        s.save(to.join(format!("{name}.png")));
    }
}
