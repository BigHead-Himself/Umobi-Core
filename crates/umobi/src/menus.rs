//! Menus of the core over the page. On a desktop each is a window of its own, here they are pictures on the same surface.

use crate::fingers::{Phase, Touch};
use egui::{ColorImage, Context, Id, LayerId, Order, PointerButton, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use umodo_core::Core;
use umodo_core::menus::Ask;
use umodo_core::menus::front::{Front, Happened, Overlay, Stand};

struct Sheet {
    id: isize,
    at: (i32, i32),
    img: Option<ColorImage>,
    texture: Option<TextureHandle>,
    size: [usize; 2],
    shown: bool,
}

type Sheets = Rc<RefCell<Vec<Sheet>>>;

struct One(isize, Sheets);

impl Overlay for One {
    fn show(&mut self, img: &ColorImage, at: (i32, i32)) {
        let mut all = self.1.borrow_mut();
        if let Some(n) = all.iter().position(|s| s.id == self.0) {
            let s = &mut all[n];
            let new = !s.shown;
            (s.at, s.size, s.img, s.shown) = (at, img.size, Some(img.clone()), true);
            if new {
                // The last one that opened is on top.
                let s = all.remove(n);
                all.push(s);
            }
        }
    }
    fn hide(&mut self) {
        if let Some(s) = self.1.borrow_mut().iter_mut().find(|s| s.id == self.0) {
            (s.shown, s.img) = (false, None);
        }
    }
    fn id(&self) -> isize {
        self.0
    }
}

impl Drop for One {
    fn drop(&mut self) {
        self.1.borrow_mut().retain(|s| s.id != self.0);
    }
}

struct Page(Sheets, isize);

impl Stand for Page {
    fn overlay(&mut self) -> Result<Box<dyn Overlay>, String> {
        self.1 += 1;
        self.0.borrow_mut().push(Sheet { id: self.1, at: (0, 0), img: None, texture: None, size: [0, 0], shown: false });
        Ok(Box::new(One(self.1, self.0.clone())))
    }
}

pub struct Menus {
    front: Front,
    sheets: Sheets,
    asks: Receiver<Ask>,
    /// The finger that is on one, or beside all of them.
    finger: Option<(i32, Option<isize>)>,
}

impl Menus {
    pub fn new(core: &Arc<Core>, bell: Arc<dyn Fn() + Send + Sync>) -> Menus {
        let sheets = Sheets::default();
        let (tx, asks) = channel();
        core.menus.listen(tx, move || bell());
        Menus { front: Front::new(core.clone(), Box::new(Page(sheets.clone(), 0))), sheets, asks, finger: None }
    }

    pub fn is_open(&self) -> bool {
        self.front.is_open()
    }

    /// Before each picture. When a menu wants the next one.
    pub fn tick(&mut self) -> Option<Duration> {
        while let Ok(a) = self.asks.try_recv() {
            self.front.ask(a);
        }
        self.front.draw_due()
    }

    /// Takes a finger while a menu is open: on one of them it presses, beside them it closes them.
    pub fn touch(&mut self, t: Touch, scale: f32, core: &Core) -> bool {
        if t.phase == Phase::Down {
            if !self.is_open() || self.finger.is_some() {
                return self.finger.is_some();
            }
            let on = self.sheets.borrow().iter().rev().find(|s| s.shown && Self::place(s, scale).contains(t.at)).map(|s| s.id);
            self.finger = Some((t.finger, on));
            if on.is_none() {
                core.menus.ask(Ask::Outside);
            }
        }
        let Some((finger, on)) = self.finger else { return false };
        if finger != t.finger {
            return true;
        }
        if let Some(id) = on {
            let at = self.sheets.borrow().iter().find(|s| s.id == id).map(|s| t.at * scale - vec2(s.at.0 as f32, s.at.1 as f32));
            if let Some(p) = at {
                self.front.happened(id, Happened::Move(p.x, p.y));
                match t.phase {
                    Phase::Down => self.front.happened(id, Happened::Button(PointerButton::Primary, true)),
                    Phase::Up => {
                        self.front.happened(id, Happened::Button(PointerButton::Primary, false));
                        self.front.draw_due();
                        self.front.happened(id, Happened::Leave);
                    }
                    _ => {}
                }
            }
        }
        if matches!(t.phase, Phase::Up | Phase::Lost) {
            self.finger = None;
        }
        true
    }

    fn place(s: &Sheet, scale: f32) -> Rect {
        Rect::from_min_size(pos2(s.at.0 as f32, s.at.1 as f32) / scale, vec2(s.size[0] as f32, s.size[1] as f32) / scale)
    }

    /// The menus that are open, over the page.
    pub fn draw(&mut self, ctx: &Context, scale: f32) {
        for s in self.sheets.borrow_mut().iter_mut() {
            if let Some(img) = s.img.take() {
                match &mut s.texture {
                    Some(t) if t.size() == img.size => t.set(img, TextureOptions::NEAREST),
                    t => *t = Some(ctx.load_texture(format!("menu {}", s.id), img, TextureOptions::NEAREST)),
                }
            }
            if !s.shown {
                s.texture = None;
                continue;
            }
            if let Some(t) = &s.texture {
                let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("menus")));
                p.image(t.id(), Self::place(s, scale), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
        }
    }
}
