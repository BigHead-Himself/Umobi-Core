//! Umokey inside Umobi: the buttons that a phone lacks, from a strip of eight of them (level 1) over the left half of a
//! keyboard (level 5) to a whole one for writing (level 0). Fingers on it never reach the app above.

use crate::fingers::{Held, Phase, Touch};
use bindcore::Code;
use egui::{Align2, Color32, CornerRadius, FontId, Key, Modifiers, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use metalcore::Theme;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cap {
    Esc,
    /// The key left of 1.
    Top,
    Tab,
    Caps,
    Shift,
    Ctrl,
    Umo,
    Alt,
    /// Taps and drags are those of the right button.
    Rm,
    /// The wheel.
    Sc,
    F(u8),
    Char(char),
    Space,
    Back,
    Enter,
    Symbols,
    /// Away with the letters.
    Hide,
    /// The phone's own keyboard instead.
    System,
    More,
    Less,
}

impl Cap {
    pub fn is_modifier(self) -> bool {
        matches!(self, Cap::Shift | Cap::Ctrl | Cap::Umo | Cap::Alt | Cap::Rm)
    }

    fn is_held(self) -> bool {
        matches!(self, Cap::Esc | Cap::Top | Cap::Tab | Cap::Caps)
    }

    fn label(self, capital: bool) -> String {
        match self {
            Cap::Esc => "Esc".into(),
            Cap::Top => "Top".into(),
            Cap::Tab => "Tab".into(),
            Cap::Caps => "Cap".into(),
            Cap::Shift => "Shift".into(),
            Cap::Ctrl => "Ctrl".into(),
            Cap::Umo => "Umo".into(),
            Cap::Alt => "Alt".into(),
            Cap::Rm => "Rm".into(),
            Cap::Sc => String::new(),
            Cap::F(n) => format!("F{n}"),
            Cap::Char(c) if capital => c.to_uppercase().collect(),
            Cap::Char(c) => c.to_string(),
            Cap::Space => "Space".into(),
            Cap::More => "more".into(),
            Cap::Less => "less".into(),
            _ => String::new(),
        }
    }

    fn icon(self) -> Option<&'static str> {
        Some(match self {
            Cap::Back => "delete",
            Cap::Enter => "corner-down-left",
            Cap::Hide => "chevron-down",
            Cap::System => "keyboard",
            _ => return None,
        })
    }

    /// The key as Windows numbers it, and as its place on a keyboard: what hotkeys are kept as.
    pub fn code(self) -> Option<(Code, Option<Code>)> {
        const ROWS: [(&str, u16); 4] = [("1234567890", 0x02), ("qwertyuiop", 0x10), ("asdfghjkl", 0x1E), ("zxcvbnm", 0x2C)];
        let v = match self {
            Cap::Esc => 0x1B,
            Cap::Top => return Some((Code(0xC0), Some(Code::place(0x29)))),
            Cap::Tab => 0x09,
            Cap::Caps => 0x14,
            Cap::Shift => 0xA0,
            Cap::Ctrl => 0xA2,
            Cap::Umo => 0x5B,
            Cap::Alt => 0xA4,
            Cap::F(n) => 0x6F + n as u16,
            Cap::Space => 0x20,
            Cap::Back => 0x08,
            Cap::Enter => 0x0D,
            Cap::Char(c) => {
                let c = c.to_ascii_lowercase();
                if let Some((n, first)) = ROWS.iter().find_map(|(r, first)| r.find(c).map(|n| (n, first))) {
                    return Some((Code(c.to_ascii_uppercase() as u16), Some(Code::place(first + n as u16))));
                }
                match c { ',' => 0xBC, '.' => 0xBE, '-' => 0xBD, '=' => 0xBB, ';' => 0xBA, '/' => 0xBF, '[' => 0xDB, ']' => 0xDD, '\\' => 0xDC, '\'' => 0xDE, _ => return None }
            }
            _ => return None,
        };
        Some((Code(v), None))
    }

    /// The key as the windows of Umodo know it.
    pub fn key(self) -> Option<Key> {
        Some(match self {
            Cap::Esc => Key::Escape,
            Cap::Top => Key::Backtick,
            Cap::Tab => Key::Tab,
            Cap::Space => Key::Space,
            Cap::Back => Key::Backspace,
            Cap::Enter => Key::Enter,
            Cap::F(n) => Key::from_name(&format!("F{n}"))?,
            Cap::Char(c) => Key::from_name(&c.to_uppercase().to_string())?,
            _ => return None,
        })
    }
}

/// What came of a finger on Umokey.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Key(Cap, bool),
    /// A key pressed and let go, with what it writes.
    Press(Cap, Option<String>),
    /// The slider, in points: up is more.
    Wheel(f32),
    /// The caret, by so many characters.
    Caret(i32),
    /// The finger has left the buttons and is on the app now, with the button it came from still down.
    Slid(Touch),
    System,
}

struct On {
    finger: i32,
    cap: Cap,
    from: Pos2,
    at: Pos2,
    /// Another finger has done something meanwhile, so that letting go does nothing.
    used: bool,
    /// It is on the app now.
    out: bool,
    again: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Capital {
    No,
    Once,
    Always,
}

pub struct Umokey {
    /// The level that shows. It is asked for by what is above, unless somebody has chosen another one.
    pub level: u8,
    by_hand: Option<u8>,
    lit: Vec<Cap>,
    on: Vec<On>,
    capital: Capital,
    symbols: bool,
    levels_until: f64,
    changed: f64,
    before: f32,
    /// A hotkey menu, a hint: what each letter does while a button is held.
    pub does: Vec<(Cap, Color32)>,
}

impl Default for Umokey {
    fn default() -> Umokey {
        Umokey { level: 1, by_hand: None, lit: vec![], on: vec![], capital: Capital::No, symbols: false, levels_until: 0.0, changed: -1.0, before: 0.0, does: vec![] }
    }
}

const THIN: f32 = 24.0;
const ROW: f32 = 42.0;
const GAP: f32 = 2.0;
/// How long it takes from one level to another.
const TURN: f64 = 0.14;

fn wide(size: Vec2) -> bool {
    size.x > size.y * 1.2
}

impl Umokey {
    /// How high it is, below a page of this size.
    pub fn high(&self, size: Vec2) -> f32 {
        let row = if wide(size) { 34.0 } else { ROW };
        match self.level {
            0 => 5.0 * row + 32.0,
            1 if wide(size) => row,
            1 => THIN + ROW,
            _ => 6.0 * (row - 2.0),
        }
    }

    /// What is above wants another level: 0 where something is written.
    pub fn wants(&mut self, level: u8, size: Vec2, now: f64) {
        let l = if level == 0 { 0 } else { self.by_hand.unwrap_or(level) };
        if l != self.level {
            (self.before, self.changed) = (self.high(size), now);
            self.level = l;
            (self.symbols, self.capital) = (false, Capital::No);
            // Fingers on buttons that are gone.
            self.on.retain(|o| o.out || o.cap.is_held() || o.cap.is_modifier());
        }
    }

    /// The buttons, and where they are.
    pub fn caps(&self, all: Rect) -> Vec<(Rect, Cap)> {
        use Cap::*;
        const STRIP: [Cap; 8] = [Esc, Top, Tab, Caps, Shift, Ctrl, Umo, Alt];
        let mut out = vec![];
        let mut row = |r: Rect, caps: &[(Cap, f32)]| {
            let sum: f32 = caps.iter().map(|c| c.1).sum();
            let mut x = r.min.x;
            for (c, w) in caps {
                let w = r.width() * w / sum;
                out.push((Rect::from_min_size(pos2(x, r.min.y), vec2(w, r.height())), *c));
                x += w;
            }
        };
        let part = |y: f32, h: f32| Rect::from_min_size(pos2(all.min.x, all.min.y + y), vec2(all.width(), h));
        let levels = self.levels_until > 0.0;
        match self.level {
            0 => {
                let h = (all.height() - 32.0) / 5.0;
                row(part(0.0, 32.0), &STRIP.map(|c| (c, 1.0)));
                let chars = |s: &str| s.chars().map(|c| (Char(c), 1.0)).collect::<Vec<_>>();
                let rows: [&str; 4] = if self.symbols { ["1234567890", "!@#$%^&*()", "-_=+[]{}\\|", ";:'\"`~<>"] } else { ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"] };
                row(part(32.0, h), &chars(rows[0]));
                row(part(32.0 + h, h), &chars(rows[1]));
                let r = part(32.0 + 2.0 * h, h);
                row(if self.symbols { r } else { r.shrink2(vec2(all.width() / 20.0, 0.0)) }, &chars(rows[2]));
                let mut last = chars(rows[3]);
                if !self.symbols {
                    last.insert(0, (Shift, 1.5));
                }
                last.push((Back, 1.5));
                row(part(32.0 + 3.0 * h, h), &last);
                row(part(32.0 + 4.0 * h, h), &[(Hide, 1.1), (Symbols, 1.4), (Char(','), 0.9), (Space, 3.8), (Char('.'), 0.9), (Char('?'), 0.9), (System, 1.0), (Enter, 1.6)]);
            }
            1 if wide(all.size() + vec2(0.0, 1.0)) && all.height() < THIN + ROW - 1.0 => {
                let mut l = if levels { vec![(Less, 1.2), (More, 1.2)] } else { vec![(Rm, 0.7), (Sc, 1.7)] };
                l.extend(STRIP.map(|c| (c, 1.0)));
                row(all, &l);
            }
            1 => {
                row(part(0.0, THIN), if levels { &[(Less, 1.0), (More, 1.0)] } else { &[(Rm, 2.0), (Sc, 6.0)] });
                row(part(THIN, all.height() - THIN), &STRIP.map(|c| (c, 1.0)));
            }
            n => {
                // Rm above Sc, half as wide as the other columns.
                let n = n.min(5) as usize;
                let cols = n as f32;
                let left = all.width() / (cols * 2.0 + 1.0);
                let h = all.height() / 6.0;
                let side = Rect::from_min_size(all.min, vec2(left, all.height()));
                let (top, low) = side.split_top_bottom_at_y(side.min.y + 2.0 * h);
                if levels {
                    row(top, &[(More, 1.0)]);
                    row(low, &[(Less, 1.0)]);
                } else {
                    row(top, &[(Rm, 1.0)]);
                    row(low, &[(Sc, 1.0)]);
                }
                let right = |y: usize| Rect::from_min_max(pos2(all.min.x + left, all.min.y + y as f32 * h), pos2(all.max.x, all.min.y + (y + 1) as f32 * h));
                let of = |first: Cap, s: &str| [(first, 1.0)].into_iter().chain(s.chars().take(n - 1).map(|c| (Char(c), 1.0))).collect::<Vec<_>>();
                row(right(0), &[(Esc, 1.0)].into_iter().chain((1..n as u8).map(|i| (F(i), 1.0))).collect::<Vec<_>>());
                row(right(1), &of(Top, "1234"));
                row(right(2), &of(Tab, "qwer"));
                row(right(3), &of(Caps, "asdf"));
                row(right(4), &of(Shift, "zxcv"));
                let mut last = vec![(Ctrl, 1.0), (Umo, 1.0), (Alt, 1.0)];
                if n > 3 {
                    last.push((Space, cols - 3.0));
                }
                row(right(5), &last);
            }
        }
        out
    }

    /// What the buttons make of a gesture on the app.
    pub fn held(&self) -> Held {
        let has = |c: Cap| self.lit.contains(&c) || self.on.iter().any(|o| o.cap == c);
        Held { mods: Modifiers { alt: has(Cap::Alt), ctrl: has(Cap::Ctrl), shift: has(Cap::Shift), mac_cmd: false, command: has(Cap::Ctrl) }, right: has(Cap::Rm), lead: has(Cap::Esc) || has(Cap::Top) }
    }

    pub fn is_lit(&self, c: Cap) -> bool {
        self.lit.contains(&c)
    }

    /// A gesture on the app begins: buttons that are held now don't do anything when they are let go.
    pub fn using(&mut self) {
        self.on.iter_mut().for_each(|o| o.used = true);
    }

    /// The gesture that the lit ones were for is over.
    pub fn done(&mut self) {
        self.lit.clear();
    }

    /// Takes a finger that is on it. None: it isn't.
    pub fn touch(&mut self, t: Touch, all: Rect) -> Option<Vec<Did>> {
        let mut did = vec![];
        if t.phase == Phase::Down {
            if !all.contains(t.at) {
                return None;
            }
            let cap = self.caps(all).into_iter().find(|c| c.0.contains(t.at)).map(|c| c.1)?;
            // Another button is held: this one is with it.
            self.on.iter_mut().for_each(|o| o.used = true);
            self.on.push(On { finger: t.finger, cap, from: t.at, at: t.at, used: false, out: false, again: t.time + 0.42 });
            if cap.is_held() {
                did.push(Did::Key(cap, true));
            }
            if cap == Cap::Back {
                did.push(Did::Press(cap, None));
            }
            return Some(did);
        }
        let n = self.on.iter().position(|o| o.finger == t.finger)?;
        let o = &mut self.on[n];
        let (was, cap) = (o.at, o.cap);
        o.at = t.at;
        if t.phase == Phase::Move {
            match cap {
                Cap::Sc => {
                    // Along the slider, whichever way it lies.
                    let d = if all.height() < 120.0 { t.at.x - was.x } else { was.y - t.at.y };
                    if o.used || o.from.distance(t.at) > 6.0 {
                        o.used = true;
                        did.push(Did::Wheel(d * 3.0));
                    }
                }
                Cap::Space => {
                    let steps = |x: f32| ((x - o.from.x) / 11.0).trunc() as i32;
                    let by = steps(t.at.x) - steps(was.x);
                    if by != 0 {
                        o.used = true;
                        did.push(Did::Caret(by));
                    }
                }
                _ if (cap.is_held() || cap.is_modifier()) && !all.expand(4.0).contains(t.at) => {
                    let phase = if o.out { Phase::Move } else { Phase::Down };
                    o.out = true;
                    did.push(Did::Slid(Touch { phase, ..t }));
                }
                _ => {}
            }
            return Some(did);
        }
        let o = self.on.remove(n);
        if o.out {
            did.push(Did::Slid(t));
        }
        if cap.is_held() {
            // Slid from one button to another: the second one is pressed with the first.
            if let Some((_, other)) = self.caps(all).into_iter().find(|c| !o.out && c.0.contains(t.at)).filter(|c| c.1 != cap && (c.1.is_held() || c.1.is_modifier())) {
                did.extend([Did::Key(other, true), Did::Key(other, false)]);
            }
            did.push(Did::Key(cap, false));
            return Some(did);
        }
        if t.phase == Phase::Lost || o.used || !self.caps(all).iter().any(|c| c.1 == cap && c.0.expand(8.0).contains(t.at)) {
            return Some(did);
        }
        match cap {
            Cap::Shift if self.level == 0 => {
                self.capital = match self.capital { Capital::No => Capital::Once, Capital::Once => Capital::Always, Capital::Always => Capital::No };
            }
            c if c.is_modifier() => {
                if self.lit.contains(&c) {
                    self.lit.retain(|l| *l != c);
                } else {
                    self.lit.push(c);
                }
                if c == Cap::Shift {
                    did.extend([Did::Key(c, true), Did::Key(c, false)]);
                }
            }
            Cap::Sc => self.levels_until = t.time + 2.5,
            Cap::More | Cap::Less => {
                let l = self.level.max(1) as i32 + if cap == Cap::More { 1 } else { -1 };
                self.by_hand = Some(l.clamp(1, 5) as u8);
                self.levels_until = t.time + 2.5;
            }
            Cap::Symbols => self.symbols = !self.symbols,
            Cap::Hide => did.push(Did::Key(Cap::Hide, false)),
            Cap::System => did.push(Did::System),
            Cap::Back => {}
            c => {
                let capital = self.capital != Capital::No;
                let text = match c { Cap::Char(x) if capital => Some(x.to_uppercase().to_string()), Cap::Char(x) => Some(x.to_string()), Cap::Space => Some(" ".into()), _ => None };
                did.push(Did::Press(c, text));
                if self.capital == Capital::Once {
                    self.capital = Capital::No;
                }
            }
        }
        Some(did)
    }

    /// Keys that are held repeat. When this is to be asked again, in seconds.
    pub fn tick(&mut self, now: f64) -> (Vec<Did>, Option<f64>) {
        let mut did = vec![];
        let mut next: Option<f64> = None;
        let mut at = |t: f64| next = Some(next.map_or(t, |n: f64| n.min(t)));
        for o in self.on.iter_mut().filter(|o| o.cap == Cap::Back) {
            if now >= o.again {
                did.push(Did::Press(o.cap, None));
                o.again = now + 0.05;
            }
            at(o.again - now);
        }
        if self.levels_until > 0.0 {
            if now >= self.levels_until {
                self.levels_until = 0.0;
            } else {
                at(self.levels_until - now);
            }
        }
        if now - self.changed < TURN {
            at(0.0);
        }
        (did, next)
    }

    pub fn draw(&self, p: &Painter, t: &Theme, all: Rect, now: f64) {
        // From the level before: it moves up or down to its height.
        let k = ((now - self.changed) / TURN).clamp(0.0, 1.0) as f32;
        let off = (1.0 - k * (2.0 - k)) * (all.height() - self.before).max(0.0);
        p.rect_filled(all.translate(vec2(0.0, off)), 0.0, t.c.panel);
        p.hline(all.x_range(), all.min.y + off, Stroke::new(1.0, t.c.border));
        let small = FontId::proportional(if all.width() > 480.0 { 13.0 } else { 11.5 });
        for (r, c) in self.caps(all) {
            let r = r.translate(vec2(0.0, off)).shrink2(vec2(GAP, if r.height() < 30.0 { 2.0 } else { 3.0 }));
            let down = self.on.iter().any(|o| o.cap == c && !o.out);
            let lit = self.lit.contains(&c) || c == Cap::Shift && self.level == 0 && self.capital != Capital::No;
            let does = self.does.iter().find(|d| d.0 == c).map(|d| d.1);
            let round = CornerRadius::same(6);
            let fill = if down { t.c.accent } else if lit { metalcore::theme::mix(t.c.raised, t.c.accent, 0.62) } else if let Some(d) = does { metalcore::theme::mix(t.c.raised, d, 0.5) } else { t.c.raised };
            p.rect(r, round, fill, Stroke::new(1.0, t.c.border), StrokeKind::Inside);
            let ink = if down || lit { t.c.on_accent } else { t.c.text };
            if let Some(i) = c.icon() {
                metalcore::icons::paint(p, r.center(), i, 17.0, ink);
            } else if c == Cap::Sc {
                // Ridges, as on a wheel.
                let along = r.width() > r.height();
                let n = ((if along { r.width() } else { r.height() }) / 9.0) as i32;
                for i in -(n / 2 - 1)..n / 2 {
                    let d = i as f32 * 9.0;
                    let (a, b) = if along { (vec2(d, -5.0), vec2(d, 5.0)) } else { (vec2(-5.0, d), vec2(5.0, d)) };
                    p.line_segment([r.center() + a, r.center() + b], Stroke::new(1.5, t.c.faint));
                }
            } else {
                let s = if c == Cap::Symbols { if self.symbols { "abc".into() } else { "#+=".to_string() } } else { c.label(self.capital != Capital::No && self.level == 0) };
                let font = if matches!(c, Cap::Char(_)) && r.height() > 30.0 { FontId::proportional(if self.level == 0 { 19.0 } else { 15.0 }) } else { small.clone() };
                p.text(r.center(), Align2::CENTER_CENTER, s, font, if c == Cap::Space { t.c.faint } else { ink });
            }
            // The letter above the finger that hides it.
            if down && self.level == 0 && let Cap::Char(x) = c {
                let b = Rect::from_center_size(pos2(r.center().x.clamp(all.min.x + 24.0, all.max.x - 24.0), r.min.y - 26.0), vec2(44.0, 48.0));
                p.rect(b, CornerRadius::same(9), t.c.raised, Stroke::new(1.0, t.c.accent), StrokeKind::Inside);
                p.text(b.center(), Align2::CENTER_CENTER, if self.capital != Capital::No { x.to_uppercase().to_string() } else { x.to_string() }, FontId::proportional(26.0), t.c.text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Vec2 = vec2(360.0, 760.0);

    fn all(u: &Umokey) -> Rect {
        Rect::from_min_max(pos2(0.0, PAGE.y - u.high(PAGE)), PAGE.to_pos2())
    }

    fn at(u: &Umokey, c: Cap) -> Pos2 {
        u.caps(all(u)).iter().find(|x| x.1 == c).unwrap_or_else(|| panic!("no {c:?} on level {}", u.level)).0.center()
    }

    fn touch(u: &mut Umokey, finger: i32, phase: Phase, at: Pos2, time: f64) -> Vec<Did> {
        let r = all(u);
        u.touch(Touch { finger, phase, at, time }, r).unwrap_or_default()
    }

    #[test]
    fn a_modifier_lights_up_and_goes_out_after_one_gesture() {
        let mut u = Umokey::default();
        let alt = at(&u, Cap::Alt);
        touch(&mut u, 0, Phase::Down, alt, 1.0);
        touch(&mut u, 0, Phase::Up, alt, 1.1);
        assert!(u.held().mods.alt && u.is_lit(Cap::Alt));
        u.done();
        assert!(!u.held().mods.alt);
        // Held down, it goes for all gestures meanwhile, and letting go does nothing.
        touch(&mut u, 0, Phase::Down, alt, 2.0);
        u.using();
        assert!(u.held().mods.alt);
        u.done();
        assert!(u.held().mods.alt);
        touch(&mut u, 0, Phase::Up, alt, 3.0);
        assert!(!u.held().mods.alt);
    }

    #[test]
    fn esc_is_held_slides_onto_the_app_and_to_another_button() {
        let mut u = Umokey::default();
        let esc = at(&u, Cap::Esc);
        assert_eq!(touch(&mut u, 0, Phase::Down, esc, 1.0), [Did::Key(Cap::Esc, true)]);
        assert!(matches!(touch(&mut u, 0, Phase::Move, pos2(100.0, 300.0), 1.1)[..], [Did::Slid(Touch { phase: Phase::Down, .. })]));
        assert!(matches!(touch(&mut u, 0, Phase::Up, pos2(100.0, 300.0), 1.2)[..], [Did::Slid(Touch { phase: Phase::Up, .. }), Did::Key(Cap::Esc, false)]));
        let alt = at(&u, Cap::Alt);
        touch(&mut u, 0, Phase::Down, esc, 2.0);
        assert_eq!(touch(&mut u, 0, Phase::Up, alt, 2.1), [Did::Key(Cap::Alt, true), Did::Key(Cap::Alt, false), Did::Key(Cap::Esc, false)]);
    }

    #[test]
    fn it_writes_and_all_levels_fit() {
        let mut u = Umokey::default();
        u.wants(0, PAGE, 0.0);
        let (shift, q, back) = (at(&u, Cap::Shift), at(&u, Cap::Char('q')), at(&u, Cap::Back));
        let shift = u.caps(all(&u)).iter().rev().find(|x| x.1 == Cap::Shift).map_or(shift, |x| x.0.center());
        touch(&mut u, 0, Phase::Down, shift, 1.0);
        touch(&mut u, 0, Phase::Up, shift, 1.1);
        for want in ["Q", "q"] {
            touch(&mut u, 0, Phase::Down, q, 2.0);
            assert_eq!(touch(&mut u, 0, Phase::Up, q, 2.1), [Did::Press(Cap::Char('q'), Some(want.into()))]);
        }
        // Backspace works at once, and again while it is held.
        assert_eq!(touch(&mut u, 0, Phase::Down, back, 3.0).len(), 1);
        assert_eq!(u.tick(3.1).0.len(), 0);
        assert_eq!(u.tick(3.5).0.len(), 1);
        assert_eq!(touch(&mut u, 0, Phase::Up, back, 3.6).len(), 0);
        for size in [PAGE, vec2(760.0, 360.0)] {
            for l in 0..=5 {
                u.level = l;
                let r = Rect::from_min_max(pos2(0.0, size.y - u.high(size)), size.to_pos2());
                let caps = u.caps(r);
                assert!(caps.iter().all(|c| r.expand(0.5).contains_rect(c.0) && c.0.width() >= 17.0 && c.0.height() >= 23.0), "level {l} at {size}: {caps:?}");
                assert!([Cap::Esc, Cap::Top, Cap::Tab, Cap::Caps, Cap::Shift, Cap::Ctrl, Cap::Umo, Cap::Alt].iter().all(|c| caps.iter().any(|x| x.1 == *c)));
            }
        }
        assert_eq!(Cap::Char('w').code(), Some((Code(b'W' as u16), Some(Code::place(0x11)))));
    }
}
