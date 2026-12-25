//! The app inside the wasm module. The host writes an `Ask` into `buffer`, calls `frame`, and reads the answer.
//! Also a plain Rust library, so that the host can run the same code natively and compare.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use umodo_sdk::protocol::{Cursor, FrameOut, Mesh, TextureChange, TextureUpdate, ViewId, ViewOut};

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Ask {
    pub page: Page,
    pub time: f64,
    pub size: [f32; 2],
    pub scale: f32,
    /// How far the list is scrolled.
    pub scroll: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Page {
    /// 100,000 rows, of which only those that show are drawn.
    List,
    /// 1,000 boxes that all move.
    Canvas,
    /// The rows of `List` as a description: the host lays them out and draws them.
    Described,
    /// 20,000 items of data filtered and sorted: work without drawing.
    Data,
}

#[derive(Serialize, Deserialize)]
pub struct Row {
    pub icon: u32,
    pub text: String,
    pub chosen: bool,
}

#[derive(Default)]
pub struct App {
    pages: BTreeMap<u8, egui::Context>,
}

impl App {
    pub fn frame(&mut self, ask: &[u8]) -> Vec<u8> {
        let ask: Ask = postcard::from_bytes(ask).expect("an Ask");
        match ask.page {
            Page::Described => {
                let first = (ask.scroll / 24.0) as usize;
                let rows: Vec<Row> = (first..first + (ask.size[1] / 24.0) as usize + 1).map(|i| Row { icon: i as u32 % 7, text: format!("Row {i}: a line of a long list, drawn only where it shows"), chosen: i % 9 == 0 }).collect();
                postcard::to_stdvec(&rows).expect("rows")
            }
            Page::Data => {
                let mut x = 0x2545_f491_4f6c_dd1du64 ^ ask.time.to_bits();
                let mut items: Vec<(u64, String)> = (0..20_000).map(|i| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    (x % 100_000, format!("item {i}"))
                }).filter(|(v, name)| v % 3 != 0 && !name.ends_with('7')).collect();
                items.sort();
                postcard::to_stdvec(&items[..50]).expect("items")
            }
            _ => self.draw(ask),
        }
    }

    fn draw(&mut self, ask: Ask) -> Vec<u8> {
        let ctx = self.pages.entry(ask.page as u8).or_default();
        let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, ask.size.into())), time: Some(ask.time), focused: true, ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ask.scale);
        let full = ctx.run_ui(raw, |ui| match ask.page {
            Page::List => {
                egui::ScrollArea::vertical().auto_shrink(false).vertical_scroll_offset(ask.scroll).show_rows(ui, 20.0, 100_000, |ui, rows| {
                    for i in rows {
                        ui.horizontal(|ui| {
                            ui.monospace(format!("{i:>6}"));
                            ui.label(format!("Row {i}: a line of a long list, drawn only where it shows"));
                        });
                    }
                });
            }
            _ => {
                let (rect, t) = (ui.max_rect(), ask.time as f32);
                for k in 0..1000 {
                    let f = k as f32;
                    let x = rect.left() + (f * 37.0 + t * (20.0 + f % 13.0)) % rect.width().max(1.0);
                    let y = rect.top() + (f * 53.0 + t * (10.0 + f % 7.0)) % rect.height().max(1.0);
                    let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(14.0 + f % 9.0, 10.0 + f % 5.0));
                    ui.painter().rect(r, 2.0, egui::ecolor::Hsva::new(f / 1000.0, 0.6, 0.8, 1.0), egui::Stroke::new(1.0, egui::Color32::BLACK), egui::StrokeKind::Inside);
                }
            }
        });
        let mut out = FrameOut { seq: 1, ..Default::default() };
        for (id, d) in full.textures_delta.set.iter().flat_map(|(id, list)| list.iter().map(move |d| (id, d))) {
            let egui::ImageData::Color(image) = &d.image;
            let egui::TextureId::Managed(id) = id else { continue };
            out.textures.push(TextureUpdate { id: *id, change: TextureChange::Set { size: image.size.map(|v| v as u32), pos: d.pos.map(|p| p.map(|v| v as u32)), linear: true, rgba: image.as_raw().to_vec() } });
        }
        let meshes = ctx.tessellate(full.shapes, ask.scale).into_iter().filter_map(|p| {
            let egui::epaint::Primitive::Mesh(m) = p.primitive else { return None };
            let r = p.clip_rect;
            Some(Mesh { clip: [r.min.x, r.min.y, r.width(), r.height()], texture: 0, vertices: bytemuck::cast_slice(&m.vertices).to_vec(), indices: bytemuck::cast_slice(&m.indices).to_vec() })
        }).collect();
        out.views.push(ViewOut { id: ViewId(ask.page as u64), meshes, cursor: Cursor::Default });
        postcard::to_stdvec(&out).expect("a frame")
    }
}

/// What the module gives the host.
#[cfg(target_arch = "wasm32")]
mod module {
    use super::App;
    use std::cell::RefCell;

    thread_local! {
        static STATE: RefCell<(App, Vec<u8>, Vec<u8>)> = RefCell::default();
    }

    /// Room for a question of `n` bytes.
    #[unsafe(no_mangle)]
    extern "C" fn buffer(n: u32) -> *mut u8 {
        STATE.with_borrow_mut(|s| {
            s.1 = vec![0; n as usize];
            s.1.as_mut_ptr()
        })
    }

    /// Draws; the answer's place in the upper half, its length in the lower.
    #[unsafe(no_mangle)]
    extern "C" fn frame() -> u64 {
        STATE.with_borrow_mut(|(app, ask, out)| {
            *out = app.frame(ask);
            (out.as_ptr() as u64) << 32 | out.len() as u64
        })
    }
}
