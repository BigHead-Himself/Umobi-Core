//! A phone without a phone: fingers from a script, and pictures in memory. For tests and for looking at pages.

use crate::fingers::{Phase, Touch};
use crate::umokey::Cap;
use crate::{Phone, Which, device};
use egui::{Color32, Pos2, Rect, pos2, vec2};
use metalcore::render::{Raster, png, texts};
use std::path::Path;
use std::sync::Arc;

pub struct Quiet {
    pub phone: Phone,
    pub size: [f32; 2],
    pub scale: f32,
    pub now: f64,
    pub texts: Vec<(String, Rect)>,
    raster: Raster,
    image: egui::ColorImage,
    next: f64,
}

impl Quiet {
    /// A page of this many points, with made-up data in the folder `home` if `fill` does that.
    pub fn new(which: Which, home: &Path, size: [f32; 2], scale: f32) -> Quiet {
        Quiet::beside(which, home, None, size, scale)
    }

    /// The same for an app that shares the folder with others, and has one of its own.
    pub fn beside(which: Which, home: &Path, own: Option<&Path>, size: [f32; 2], scale: f32) -> Quiet {
        Quiet::on(Arc::new(device::Nothing), which, home, own, size, scale)
    }

    /// The same on a phone that does something. A process has only one core, so only one of these.
    pub fn on(device: Arc<dyn device::Device>, which: Which, home: &Path, own: Option<&Path>, size: [f32; 2], scale: f32) -> Quiet {
        let mut phone = Phone::new(which, home.to_path_buf(), own.map(Path::to_path_buf), device, Default::default(), Arc::new(|| ())).unwrap();
        phone.shell.apps.patient = true;
        phone.shell.texts = true;
        let mut q = Quiet { phone, size, scale, now: 1.0, texts: vec![], raster: Raster::default(), image: Default::default(), next: 0.0 };
        q.resize(size);
        q
    }

    pub fn resize(&mut self, size: [f32; 2]) {
        self.size = size;
        self.phone.resize([(size[0] * self.scale) as u32, (size[1] * self.scale) as u32], self.scale);
    }

    pub fn frame(&mut self, after: f64, draw: bool) {
        self.now += after;
        let (mut out, next) = self.phone.frame(self.now);
        self.raster.update(&out.textures_delta);
        let mut t = self.phone.shell.picture_texts(self.phone.shell.front);
        t.append(&mut texts(&out.shapes));
        self.texts = t;
        let what = self.phone.ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        if draw {
            self.image = self.raster.paint([(self.size[0] * self.scale) as usize, (self.size[1] * self.scale) as usize], self.scale, Color32::BLACK, &what);
        }
        self.raster.free(&out.textures_delta);
        out.textures_delta.clear();
        self.next = next;
    }

    /// Pictures until nothing moves any more, the last one painted.
    pub fn settle(&mut self) -> &mut Quiet {
        for _ in 0..80 {
            self.frame(1.0 / 60.0, false);
            if self.next > 0.2 && !self.phone.shell.busy() {
                break;
            }
        }
        self.frame(1.0 / 60.0, true);
        self
    }

    pub fn wait(&mut self, s: f64) -> &mut Quiet {
        self.frame(s, false);
        self.settle()
    }

    pub fn says(&self, what: &str) -> bool {
        self.texts.iter().any(|t| t.0.contains(what))
    }

    pub fn find(&self, what: &str) -> Pos2 {
        let same = self.texts.iter().rev().find(|t| t.0 == what);
        let r = same.or_else(|| self.texts.iter().rev().find(|t| t.0.contains(what)));
        r.unwrap_or_else(|| panic!("{what} isn't on the page: {:?}", self.texts.iter().map(|t| &t.0).collect::<Vec<_>>())).1.center()
    }

    pub fn finger(&mut self, finger: i32, phase: Phase, at: Pos2) {
        self.phone.touch(Touch { finger, phase, at, time: self.now });
        self.frame(1.0 / 60.0, false);
    }

    pub fn tap_at(&mut self, at: Pos2) -> &mut Quiet {
        self.finger(0, Phase::Down, at);
        self.finger(0, Phase::Up, at);
        self.settle()
    }

    pub fn tap(&mut self, what: &str) -> &mut Quiet {
        let at = self.find(what);
        self.tap_at(at)
    }

    /// A long touch.
    pub fn hold_at(&mut self, at: Pos2) -> &mut Quiet {
        self.finger(0, Phase::Down, at);
        for _ in 0..32 {
            self.frame(1.0 / 60.0, false);
        }
        self.finger(0, Phase::Up, at);
        self.settle()
    }

    pub fn drag(&mut self, from: Pos2, to: Pos2) -> &mut Quiet {
        self.finger(0, Phase::Down, from);
        self.frame(1.0 / 60.0, false);
        for i in 1..=12 {
            self.finger(0, Phase::Move, from + (to - from) * (i as f32 / 12.0));
        }
        self.finger(0, Phase::Up, to);
        self.settle()
    }

    /// Where a button of Umokey is.
    pub fn cap(&self, c: Cap) -> Pos2 {
        let high = self.phone.umokey.high(vec2(self.size[0], self.size[1]));
        let all = Rect::from_min_max(pos2(0.0, self.size[1] - high), pos2(self.size[0], self.size[1]));
        let caps = self.phone.umokey.caps(all);
        // The Shift of the letters is below the one of the strip.
        caps.iter().rev().find(|x| x.1 == c).unwrap_or_else(|| panic!("no {c:?} on level {}", self.phone.umokey.level)).0.center()
    }

    pub fn save(&self, to: &Path) {
        std::fs::write(to, png(&self.image)).unwrap();
    }
}
