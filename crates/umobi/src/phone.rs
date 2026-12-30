//! The whole of Umobi, without the system's own part: the core, the windows' shell with one window over the page, Umokey
//! below it, and menus over it. The system gives it fingers and asks it for pictures.

use crate::Which;
use crate::device::{Body, Device, Shared};
use crate::fingers::{Fingers, Held, Phase, Touch};
use crate::menus::Menus;
use crate::umokey::{Cap, Did, Umokey};
use bindcore::Code;
use egui::{Context, Event, FullOutput, Id, Key, LayerId, Modifiers, Order, Pos2, RawInput, Rect, Vec2, pos2, vec2};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use umodo_core::os::hot::{self, Hooked};
use umodo_core::{Core, Home, desk, services};
use umodo_formats::doc::File;
use umodo_formats::types::common::Head;
use umodo_formats::types::own::{Brings, Package, PackageType};
use umodo_formats::types::work::Work;
use umodo_sdk::{Hello, Manifest};
use umodo_shell::Shell;

type Want = Box<dyn FnOnce(&mut Shell) + Send>;

/// Tells the other Umobi apps that this one is there: what it is called, what it has, and the start of its links.
fn introduce(home: &Home, which: &Which, manifests: &[Manifest]) {
    let own = manifests.iter().find(|m| m.name == which.name);
    let head = Head { title: Some(which.title.into()), icon: own.map(|m| m.icon.clone()), about: own.map(|m| m.about.clone()), ..Head::new("package", 1) };
    let areas = manifests.iter().flat_map(|m| m.areas.iter().filter(|a| !a.hidden).map(move |a| Brings { name: format!("{}/{}", m.name, a.name), title: Some(a.title.clone()), icon: Some(a.icon.clone()), ..Default::default() })).collect();
    let runs = [("phone".to_string(), vec![format!("https://{}.umobi.org/open/", which.name)])].into();
    let p = Package { head, package: which.name.into(), r#type: PackageType::App, version: umodo_core::home::VERSION.into(), runs, areas, ..Default::default() };
    let to = home.root.join("apps").join(format!("{}.json", which.name));
    let mut f = File::new(p);
    if std::fs::read_to_string(&to).ok().as_deref() != Some(f.text().as_str()) {
        let _ = std::fs::create_dir_all(home.root.join("apps")).map_err(|e| e.to_string()).and_then(|_| f.save(&to).map(|_| ()));
    }
}

pub struct Phone {
    pub shell: Shell,
    pub ctx: Context,
    pub core: Arc<Core>,
    pub umokey: Umokey,
    pub shared: Arc<Shared>,
    device: Arc<dyn Device>,
    first: &'static str,
    wants: Arc<Mutex<Vec<Want>>>,
    fingers: Fingers,
    menus: Menus,
    keys: Hooked,
    touches: VecDeque<Touch>,
    /// For this picture, and for the one after it.
    events: Vec<Event>,
    after: Vec<Event>,
    /// Fingers that have moved from a button onto the page.
    slid: Vec<i32>,
    /// Since when the page has had to find out what is under a finger that came down, and for how many pictures.
    came: Option<(f64, u8)>,
    /// In pixels, and how many of them are a point.
    size: Vec2,
    scale: f32,
    writing: bool,
    /// The letters were put away by hand.
    away: bool,
    /// The phone's own keyboard is used.
    own: bool,
    around: Option<[u8; 3]>,
    backed: f64,
    kept: (f64, String),
    session: PathBuf,
    started: bool,
}

impl Phone {
    /// `root`: the main folder. `own`: the app's own, if other Umobi apps have the main one too. `bell` says that a new picture
    /// is wanted, from any thread.
    pub fn new(which: Which, root: PathBuf, own: Option<PathBuf>, device: Arc<dyn Device>, shared: Arc<Shared>, bell: Arc<dyn Fn() + Send + Sync>) -> Result<Phone, String> {
        let manifests: Vec<_> = which.apps.iter().map(|m| m().manifest()).collect();
        let body = Body { device: device.clone(), shared: shared.clone(), bell: bell.clone() };
        let home = match own {
            Some(own) => Home::open_shared(own.join("local"), root.clone(), which.name)?,
            None => Home::open(&root)?,
        };
        introduce(&home, &which, &manifests);
        let core = Core::open(home, Arc::new(body), manifests.clone()).share();
        core.track();
        core.in_front.store(true, Ordering::Relaxed);
        core.hooked.store(true, Ordering::Relaxed);
        hot::front(&core, umodo_core::sys::Window { app: "umodo".into(), title: which.title.into(), ..Default::default() });
        let (tx, rx) = channel();
        let keys = Hooked::new(&core, tx, || false);
        let c = core.clone();
        std::thread::Builder::new().name("mobiboard".into()).spawn(move || hot::run(c, rx)).map_err(|e| e.to_string())?;
        let menus = Menus::new(&core, bell.clone());
        let hello = Hello { folder: root.to_string_lossy().replace('\\', "/"), own: core.home.local("apps").to_string_lossy().replace('\\', "/"), now: core.stands_at(), look: services::look(&core), touch: true, ..Default::default() };
        let ring = bell.clone();
        let mut shell = Shell::new(hello, Arc::new(move || ring()), Arc::new(desk::Of(core.clone())));
        for (m, make) in manifests.iter().zip(&which.apps) {
            shell.add(Arc::new(services::For(core.clone(), m.name.clone())), *make);
        }
        shell.zoom = core.settings.get("umodo", "zoom").as_f64().unwrap_or(100.0) as f32 / 100.0;
        let wants: Arc<Mutex<Vec<Want>>> = Default::default();
        let to = wants.clone();
        core.listen(move |f| {
            to.lock().unwrap().push(f);
            bell();
        });
        core.watch();
        let session = core.home.local("settings/session.uwork");
        Ok(Phone {
            shell,
            ctx: Context::default(),
            core,
            umokey: Umokey::default(),
            shared,
            device,
            first: which.first,
            wants,
            fingers: Fingers::default(),
            menus,
            keys,
            touches: VecDeque::new(),
            events: vec![],
            after: vec![],
            slid: vec![],
            came: None,
            size: vec2(1.0, 1.0),
            scale: 1.0,
            writing: false,
            away: false,
            own: false,
            around: None,
            backed: 0.0,
            kept: (0.0, String::new()),
            session,
            started: false,
        })
    }

    /// The size of the page in pixels, and how many of them are a point.
    pub fn resize(&mut self, size: [u32; 2], scale: f32) {
        (self.size, self.scale) = (vec2(size[0].max(1) as f32, size[1].max(1) as f32), scale.max(0.5));
        let mut p = self.shared.page.lock().unwrap();
        (p.0, p.1) = ([self.size.x, self.size.y - self.umokey.high(self.page()) * self.scale], self.scale);
    }

    /// The page in points.
    fn page(&self) -> Vec2 {
        self.size / self.scale
    }

    fn strip(&self) -> Rect {
        let p = self.page();
        Rect::from_min_max(pos2(0.0, p.y - self.umokey.high(p)), p.to_pos2())
    }

    /// A finger, in points.
    pub fn touch(&mut self, t: Touch) {
        self.touches.push_back(t);
    }

    /// Text from the phone's own keyboard, or from one that is plugged in.
    pub fn text(&mut self, s: &str) {
        for c in s.chars() {
            self.press(Cap::Char(c), Some(c.to_string()), Modifiers::default());
        }
    }

    pub fn key(&mut self, key: Key, down: bool, modifiers: Modifiers) {
        let e = Event::Key { key, physical_key: None, pressed: down, repeat: false, modifiers };
        if down { self.events.push(e) } else { self.after.push(e) }
    }

    /// Whether the page is being written on.
    pub fn is_writing(&self) -> bool {
        self.writing
    }

    /// The Back of the system: closes what is on top, and leaves when nothing is.
    pub fn back(&mut self, now: f64) {
        if self.menus.is_open() {
            return self.core.menus.ask(umodo_core::menus::Ask::Close);
        }
        if self.writing && !self.away && !self.own {
            self.away = true;
            return;
        }
        if now - self.backed < 1.6 {
            self.device.leave();
        }
        self.backed = now;
        self.strike(Cap::Esc, Modifiers::default());
    }

    /// Ctrl+C, X and V as what they stand for: fields and pages know copying, cutting and pasting, not these keys.
    fn edits(&mut self) {
        for e in &mut self.events {
            let Event::Key { key, pressed: true, modifiers: m, .. } = e else { continue };
            *e = match key {
                Key::C if m.command_only() => Event::Copy,
                Key::X if m.command_only() => Event::Cut,
                Key::V if m.command_only() => match self.core.sys.clip().and_then(|c| c.text) {
                    Some(t) => Event::Paste(t.replace("\r\n", "\n")),
                    None => continue,
                },
                _ => continue,
            };
        }
    }

    fn feed(&mut self, c: Cap, down: bool, types: Option<char>) -> bool {
        let Some((code, place)) = c.code() else { return true };
        let at = self.fingers.at * self.scale;
        !self.keys.feed(code, place, down, (at.x as i32, at.y as i32), types)
    }

    /// Down in this picture and up in the next one.
    fn strike(&mut self, c: Cap, modifiers: Modifiers) {
        if let Some(key) = c.key() {
            let e = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            self.events.push(e(true));
            self.after.push(e(false));
        }
    }

    fn press(&mut self, c: Cap, text: Option<String>, m: Modifiers) {
        let held: Vec<Code> = [(m.ctrl, 0xA2), (m.shift, 0xA0), (m.alt, 0xA4)].into_iter().filter(|x| x.0).map(|x| Code(x.1)).collect();
        for h in &held {
            self.keys.feed(*h, None, true, (0, 0), None);
        }
        let pass = self.feed(c, true, text.as_ref().and_then(|t| t.chars().next()));
        self.feed(c, false, None);
        for h in held.iter().rev() {
            self.keys.feed(*h, None, false, (0, 0), None);
        }
        if !pass {
            return;
        }
        if m != Modifiers::default() {
            self.events.push(Event::ModifiersChanged(m));
            self.after.push(Event::ModifiersChanged(Modifiers::default()));
        }
        self.strike(c, m);
        if let Some(t) = text.filter(|_| !m.ctrl && !m.alt) {
            self.events.push(Event::Text(t));
        }
    }

    fn does(&mut self, did: Vec<Did>, drags: bool) {
        for d in did {
            match d {
                Did::Key(Cap::Hide, _) => self.away = true,
                Did::Key(c, down) => {
                    let pass = self.feed(c, down, None);
                    if c == Cap::Shift || c == Cap::Alt || c == Cap::Ctrl {
                        // Only taps of them come this way: tiling mode, or the hotkeys with Esc and Alt.
                        let m = if down { self.umokey.held().mods | Modifiers { shift: c == Cap::Shift, alt: c == Cap::Alt, ctrl: c == Cap::Ctrl, ..Default::default() } } else { Modifiers::default() };
                        if down { self.events.push(Event::ModifiersChanged(m)) } else { self.after.push(Event::ModifiersChanged(m)) }
                    } else if let (Some(key), true) = (c.key(), pass || !down) {
                        let e = Event::Key { key, physical_key: None, pressed: down, repeat: false, modifiers: self.umokey.held().mods };
                        // A tap is down in one picture and up in the next.
                        if down { self.events.push(e) } else { self.after.push(e) }
                    }
                }
                Did::Press(c, text) => {
                    let m = self.umokey.held().mods;
                    self.press(c, text, m);
                    self.umokey.done();
                }
                Did::Wheel(by) => {
                    let m = self.umokey.held().mods;
                    if !self.fingers.is_busy() {
                        let at = pos2(self.page().x / 2.0, self.strip().min.y / 2.0);
                        let at = if self.fingers.at == Pos2::ZERO { at } else { self.fingers.at };
                        self.fingers.point(at, &mut self.events);
                    }
                    self.events.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, by), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: m });
                }
                Did::Caret(by) => {
                    let c = if by < 0 { Key::ArrowLeft } else { Key::ArrowRight };
                    for pressed in (0..by.abs()).flat_map(|_| [true, false]) {
                        self.events.push(Event::Key { key: c, physical_key: None, pressed, repeat: false, modifiers: Modifiers::default() });
                    }
                }
                Did::Slid(t) => {
                    if t.phase == Phase::Down {
                        self.slid.push(t.finger);
                    }
                    self.on_page(t, drags, true);
                }
                Did::System => {
                    self.own = true;
                    self.device.keyboard(true);
                }
            }
        }
    }

    /// A finger on the page itself. `slid`: it came from a button, and is on its way up from there.
    fn on_page(&mut self, t: Touch, drags: bool, slid: bool) {
        if self.menus.touch(t, self.scale, &self.core) {
            return;
        }
        if t.phase == Phase::Down {
            self.umokey.using();
            self.away = false;
            self.came = Some((t.time, 0));
        }
        let mut held = self.umokey.held();
        held.lead &= !slid;
        // While tiling, Shift is what has turned it on.
        if self.is_tiling() {
            held.mods.shift = false;
        }
        let came = self.fingers.touch(t, held, drags, &mut self.events);
        self.shared.page.lock().unwrap().2 = [t.at.x * self.scale, t.at.y * self.scale];
        if came.buzz {
            self.device.buzz();
        }
        if came.done {
            if self.is_tiling() && self.umokey.is_lit(Cap::Shift) {
                self.after.extend([Event::ModifiersChanged(Modifiers::SHIFT), Event::ModifiersChanged(Modifiers::default())]);
            }
            self.umokey.done();
        }
    }

    fn is_tiling(&self) -> bool {
        self.shell.contexts(self.shell.front).contains("core:tiling")
    }

    fn fingers(&mut self, now: f64) {
        // What is under a finger is only known after a picture with it.
        if let Some((at, pictures)) = &mut self.came {
            // The app draws one with the finger over it, and then the shell knows.
            *pictures += 1;
            if *pictures < 2 || self.shell.busy() && now - *at < 0.06 {
                return;
            }
            self.came = None;
        }
        while let Some(t) = self.touches.pop_front() {
            let strip = self.strip();
            let drags = self.shell.drags.get();
            match self.umokey.touch(t, strip) {
                Some(did) => {
                    self.does(did, drags);
                    if t.phase == Phase::Up {
                        self.slid.retain(|f| *f != t.finger);
                    }
                }
                None => self.on_page(t, drags, false),
            }
            if t.phase == Phase::Down && self.came.is_some() {
                break;
            }
        }
    }

    /// Which level of Umokey is wanted, by what is written on or worked in.
    fn level(&self) -> u8 {
        if self.writing && !self.away && !self.own {
            return 0;
        }
        let at = self.shell.window(self.shell.front).and_then(|w| {
            let k = w.now();
            k.focus.and_then(|f| k.inner.get(&f)).map(|i| (i.now().app.clone(), i.now().kind.clone()))
        });
        match at {
            Some((app, kind)) if app == "drawdoo" && kind == "board" => 5,
            _ => 1,
        }
    }

    /// What is open when it starts.
    fn start(&mut self) {
        self.started = true;
        let before = self.core.settings.is_on("umodo", "restore").then(|| File::<Work>::load(&self.session).ok()).flatten();
        match before {
            Some(w) if !w.data.windows.is_empty() => self.shell.open_work(&w.data, None),
            _ => {
                let (app, kind) = self.first.split_once('/').unwrap_or((self.first, ""));
                let w = self.shell.open_window(app);
                if !kind.is_empty() {
                    self.shell.open_or_focus(app, kind, "here");
                }
                self.shell.front = w;
            }
        }
    }

    /// Opens something: from a link, or a file that another app shares.
    pub fn open(&mut self, app: &str, kind: &str) {
        self.shell.open_or_focus(app, kind, "");
    }

    /// One picture. When the next one is wanted, in seconds; infinite: when something happens.
    pub fn frame(&mut self, now: f64) -> (FullOutput, f64) {
        if !self.started {
            self.start();
        }
        let mut next = f64::INFINITY;
        for f in std::mem::take(&mut *self.wants.lock().unwrap()) {
            f(&mut self.shell);
        }
        self.keys.again();
        self.keys.tick();
        if let Some(n) = self.keys.next() {
            next = next.min(n / 1000.0);
        }
        self.events.append(&mut self.after);
        self.events.append(&mut self.fingers.later());
        self.fingers(now);
        let (came, again) = self.fingers.tick(now, &mut self.events);
        if came.buzz {
            self.device.buzz();
        }
        next = again.map_or(next, |a| next.min(a));
        let (did, again) = self.umokey.tick(now);
        self.does(did, false);
        next = again.map_or(next, |a| next.min(a));
        self.events.append(&mut self.shared.events.lock().unwrap());
        self.edits();
        if let Some(d) = self.menus.tick() {
            next = next.min(d.as_secs_f64());
        }

        let page = self.page();
        self.umokey.wants(self.level(), page, now);
        let strip = self.strip();
        let size = vec2(page.x, strip.min.y.max(40.0));
        self.shared.page.lock().unwrap().0 = [size.x * self.scale, size.y * self.scale];
        // Umokey is on the page too, but the windows and menus keep clear of it.
        let safe = egui::SafeAreaInsets(egui::epaint::MarginF32 { bottom: page.y - size.y, ..Default::default() });
        let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, page)), safe_area_insets: Some(safe), time: Some(now), events: std::mem::take(&mut self.events), focused: true, max_texture_side: Some(4096), ..Default::default() };
        raw.viewports.entry(raw.viewport_id).or_default().native_pixels_per_point = Some(self.scale);
        let win = self.shell.front;
        self.shell.before(&self.ctx);
        let (shell, umokey, menus, scale) = (&mut self.shell, &self.umokey, &mut self.menus, self.scale);
        let out = self.ctx.run_ui(raw, |ui| {
            shell.show(ui, win);
            let ctx = ui.ctx();
            menus.draw(ctx, scale);
            let t = metalcore::Theme::of(ctx);
            let p = egui::Painter::new(ctx.clone(), LayerId::new(Order::Tooltip, Id::unique("umokey")), Rect::from_min_size(Pos2::ZERO, page));
            umokey.draw(&p, &t, strip, now);
        });
        let writing = out.platform_output.ime.is_some();
        if writing != self.writing {
            self.writing = writing;
            self.away = false;
            next = 0.0;
            if !writing && std::mem::take(&mut self.own) {
                self.device.keyboard(false);
            }
        }
        for c in &out.platform_output.commands {
            match c {
                egui::OutputCommand::CopyText(t) => {
                    let _ = self.core.sys.copy(&umodo_core::sys::Clip::text(t.clone()));
                }
                egui::OutputCommand::OpenUrl(u) => {
                    let _ = self.device.open(&u.url);
                }
                _ => {}
            }
        }
        let t = metalcore::Theme::of(&self.ctx);
        let c = t.c.panel.to_array();
        let c = [c[0], c[1], c[2]];
        if self.around != Some(c) {
            self.around = Some(c);
            self.device.around(c, c.iter().map(|x| *x as u32).sum::<u32>() > 380);
        }
        self.asked();
        self.keep(now);
        if let Some(v) = out.viewport_output.get(&egui::ViewportId::ROOT) {
            next = next.min(v.repaint_delay.as_secs_f64());
        }
        if !self.after.is_empty() || !self.touches.is_empty() || !self.wants.lock().unwrap().is_empty() {
            next = 0.0;
        }
        (out, next)
    }

    /// What the shell wants of the system. There is one window, and it covers the page.
    fn asked(&mut self) {
        use umodo_shell::Ask;
        for a in std::mem::take(&mut self.shell.asks) {
            match a {
                Ask::Front(w) => self.shell.front = w,
                Ask::Minimize(_) | Ask::Quit | Ask::End => self.device.leave(),
                _ => {}
            }
        }
        // Another window is another page: the newest one is seen, and the one before it comes back when that is closed.
        if self.shell.window(self.shell.front).is_none() {
            match self.shell.windows.last() {
                Some(w) => self.shell.front = w.id,
                None => {
                    self.shell.open_window("launcher");
                }
            }
        }
    }

    /// Keeps what is open, a little while after it has changed.
    fn keep(&mut self, now: f64) {
        if self.shell.changed && now - self.kept.0 > 2.0 {
            self.shell.changed = false;
            self.kept.0 = now;
            self.save();
        }
    }

    pub fn save(&mut self) {
        *self.core.opened.write().unwrap() = self.shell.open_apps();
        if self.shell.windows.iter().all(|w| w.popup) {
            return;
        }
        let mut f = File::new(self.shell.as_work());
        let t = f.text();
        if t != self.kept.1 && f.save(&self.session).is_ok() {
            self.kept.1 = t;
        }
    }

    /// What the buttons are held to: for tests.
    pub fn held(&self) -> Held {
        self.umokey.held()
    }
}
