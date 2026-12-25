//! What is on the screen: the desktop's prototype window as it is ("shell"), or a page made for a phone ("phone").

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use umodo_layout::{AppCatalog, Session, Workspace};
use umodo_shell::Shell;

const BACK: Color32 = Color32::from_rgb(18, 18, 26);
const BOX: Color32 = Color32::from_rgb(38, 35, 54);
const VIOLET: Color32 = Color32::from_rgb(138, 99, 255);
const TEAL: Color32 = Color32::from_rgb(64, 214, 178);
const WHITE: Color32 = Color32::from_rgb(236, 233, 245);

pub enum Pages {
    Desktop(Box<Shell>),
    Phone(Phone),
}

impl Pages {
    pub fn new(name: &str) -> Pages {
        if name == "shell" {
            let catalog = AppCatalog::from_yaml(include_str!("apps.yaml")).expect("the catalogue parses");
            Pages::Desktop(Box::new(Shell::new(Session::new(Workspace::starter(&catalog), catalog))))
        } else {
            Pages::Phone(Phone { text: String::new(), said: String::new(), zoom: 1.0, by: egui::Vec2::ZERO, value: 0.4, armed: None, moving: name == "moving" })
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        match self {
            Pages::Desktop(s) => s.ui(ui),
            Pages::Phone(p) => p.ui(ui),
        }
    }
}

pub struct Phone {
    text: String,
    said: String,
    zoom: f32,
    by: egui::Vec2,
    value: f32,
    armed: Option<usize>,
    moving: bool,
}

impl Phone {
    /// A text line, a canvas for two fingers, a long list, and the strip of buttons at the bottom.
    fn ui(&mut self, ui: &mut egui::Ui) {
        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0.0, BACK);
        let strip = Rect::from_min_max(pos2(all.min.x, all.max.y - 56.0), all.max);
        let (line, rest) = Rect::from_min_max(all.min + vec2(10.0, 10.0), pos2(all.max.x - 10.0, strip.min.y - 6.0)).split_top_bottom_at_y(all.min.y + 50.0);
        let (canvas, list) = rest.split_top_bottom_at_fraction(0.42);

        let edit = ui.put(line, egui::TextEdit::singleline(&mut self.text).hint_text("Type here").font(FontId::proportional(18.0)));
        if !edit.has_focus() && ui.ctx().memory(|m| m.focused().is_none()) {
            edit.request_focus();
        }
        if self.text != self.said {
            crate::log(&format!("the line says {:?}", self.text));
            self.said.clone_from(&self.text);
        }

        self.canvas(ui, canvas.shrink(4.0));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(4.0)));
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut inside, |ui| {
            for i in 0..400 {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                if ui.is_rect_visible(r) {
                    let p = ui.painter();
                    p.rect_filled(r.shrink(2.0), CornerRadius::same(8), BOX);
                    p.circle_filled(pos2(r.min.x + 22.0, r.center().y), 9.0, if i % 3 == 0 { TEAL } else { VIOLET });
                    p.text(pos2(r.min.x + 42.0, r.center().y), Align2::LEFT_CENTER, format!("Row {i}: a line of a list, é ñ € Ü"), FontId::proportional(15.0), WHITE);
                }
            }
        });
        let w = strip.width() / 6.0;
        for (i, name) in ["Rm", "Ctrl", "Alt", "Shift", "Tab", "⏏"].iter().enumerate() {
            let r = Rect::from_min_size(pos2(strip.min.x + w * i as f32, strip.min.y), vec2(w, strip.height())).shrink(3.0);
            if ui.interact(r, ui.scope_id().with(i), Sense::click()).clicked() {
                self.armed = if self.armed == Some(i) { None } else { Some(i) };
            }
            ui.painter().rect_filled(r, CornerRadius::same(9), if self.armed == Some(i) { VIOLET } else { BOX });
            ui.painter().text(r.center(), Align2::CENTER_CENTER, name, FontId::proportional(15.0), WHITE);
        }
        if self.moving {
            ui.ctx().request_repaint();
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, r: Rect) {
        let got = ui.interact(r, ui.scope_id().with("canvas"), Sense::drag());
        let two = ui.ctx().multi_touch().filter(|t| r.contains(t.center_pos));
        if let Some(t) = two {
            let at = t.center_pos - r.min - self.by;
            self.zoom = (self.zoom * t.zoom_delta).clamp(0.2, 5.0);
            self.by += at - at * t.zoom_delta + t.translation_delta;
        } else if got.dragged() {
            self.by += got.drag_delta();
        }
        if self.moving {
            self.value = (ui.input(|i| i.time) as f32 * 2.0).sin() * 0.5 + 0.5;
        }
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, CornerRadius::same(10), Color32::from_rgb(26, 25, 36));
        let at = |x: f32, y: f32| -> Pos2 { r.min + self.by + vec2(x, y) * self.zoom };
        for i in 0..12 {
            let (x, y) = (14.0 + 116.0 * (i % 6) as f32, 16.0 + 112.0 * (i / 6) as f32);
            let b = Rect::from_min_max(at(x, y), at(x + 96.0, y + 84.0));
            if i % 6 < 5 {
                let (a, z) = (at(x + 96.0, y + 42.0), at(x + 116.0, y + 42.0 + 12.0 * (self.value - 0.5)));
                p.add(egui::epaint::CubicBezierShape::from_points_stroke([a, a + vec2(12.0, 0.0) * self.zoom, z - vec2(12.0, 0.0) * self.zoom, z], false, Color32::TRANSPARENT, Stroke::new(2.5 * self.zoom, TEAL)));
            }
            p.rect(b, CornerRadius::same((8.0 * self.zoom) as u8), BOX, Stroke::new(1.0, VIOLET), StrokeKind::Inside);
            p.text(at(x + 10.0, y + 16.0), Align2::LEFT_CENTER, format!("Box {}", i + 1), FontId::proportional(13.0 * self.zoom), WHITE);
            for k in 0..4 {
                let h = 34.0 * ((i + k) as f32 * 1.7 + self.value * 3.0).sin().abs() + 6.0;
                p.rect_filled(Rect::from_min_max(at(x + 12.0 + 19.0 * k as f32, y + 76.0 - h), at(x + 26.0 + 19.0 * k as f32, y + 76.0)), 2.0, if k % 2 == 0 { VIOLET } else { TEAL });
            }
        }
    }
}
