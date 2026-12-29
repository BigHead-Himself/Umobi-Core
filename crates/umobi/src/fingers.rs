//! What fingers do on the screen, as what a mouse does there. A tap clicks, a finger that moves scrolls (or drags what takes
//! a drag at once, such as a slider), and a long touch is the right button, or drags an item. Two fingers scroll and zoom.

use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    /// The system has taken it for itself.
    Lost,
}

/// One finger: where it is, in points, and when, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub finger: i32,
    pub phase: Phase,
    pub at: Pos2,
    pub time: f64,
}

/// What the buttons beside the screen make of the next gesture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub mods: Modifiers,
    pub right: bool,
    /// A key that leads others: with it, a finger that moves drags, as for jumping and diving.
    pub lead: bool,
}

/// How far a finger may stray and still taps.
const NEAR: f32 = 9.0;
/// After how many seconds a touch is a long one.
const LONG: f64 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Nothing,
    /// It hasn't shown yet what it wants.
    Waits { since: f64 },
    Drags(PointerButton),
    Scrolls,
    /// Long enough for the right button. Moving it now drags instead.
    Long,
    Two { middle: Pos2, apart: f32 },
    /// Done with, until all fingers are up.
    Over,
}

/// What else came of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Came {
    /// The phone is to buzz: a long touch was long enough.
    pub buzz: bool,
    /// The gesture is over: buttons that were on for it go out.
    pub done: bool,
}

pub struct Fingers {
    down: Vec<(i32, Pos2)>,
    from: Pos2,
    doing: Doing,
    /// Where the first finger was, and when.
    trail: Vec<(f64, Pos2)>,
    /// It still scrolls after the finger has left.
    glide: Vec2,
    last: f64,
    /// For the next picture: a click is a button that goes down in one and up in the next.
    later: Vec<Event>,
    held: Held,
    /// Where the pointer was left.
    pub at: Pos2,
    /// It is still there, though no finger is; and for a picture already.
    there: bool,
    rests: bool,
}

impl Default for Fingers {
    fn default() -> Fingers {
        Fingers { down: vec![], from: Pos2::ZERO, doing: Doing::Nothing, trail: vec![], glide: Vec2::ZERO, last: 0.0, later: vec![], held: Held::default(), at: Pos2::ZERO, there: false, rests: false }
    }
}

impl Fingers {
    fn button(&self, pos: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton { pos, button, pressed, modifiers: self.held.mods }
    }

    fn click(&mut self, button: PointerButton, out: &mut Vec<Event>) {
        out.push(self.button(self.from, button, true));
        self.later.push(self.button(self.from, button, false));
    }

    fn wheel(&self, delta: Vec2) -> Event {
        Event::MouseWheel { unit: MouseWheelUnit::Point, delta, phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: self.held.mods }
    }

    /// Puts the pointer somewhere without a finger, for the wheel.
    pub fn point(&mut self, at: Pos2, out: &mut Vec<Event>) {
        (self.at, self.there, self.rests) = (at, true, false);
        out.push(Event::PointerMoved(at));
    }

    pub fn is_busy(&self) -> bool {
        !self.down.is_empty()
    }

    /// A finger came, moved or left. `drags`: what is under it takes a drag at once.
    pub fn touch(&mut self, t: Touch, held: Held, drags: bool, out: &mut Vec<Event>) -> Came {
        let mut came = Came::default();
        let first = self.down.first().is_some_and(|f| f.0 == t.finger);
        match t.phase {
            Phase::Down => {
                (self.there, self.rests) = (true, false);
                self.down.push((t.finger, t.at));
                if self.down.len() == 1 {
                    // A list that still moves is only stopped by a touch.
                    let stopped = self.glide.length() > 120.0;
                    (self.held, self.from, self.at) = (held, t.at, t.at);
                    (self.glide, self.trail) = (Vec2::ZERO, vec![(t.time, t.at)]);
                    self.doing = if stopped { Doing::Over } else { Doing::Waits { since: t.time } };
                    if held.mods != Modifiers::default() {
                        out.push(Event::ModifiersChanged(held.mods));
                    }
                    out.push(Event::PointerMoved(t.at));
                } else if self.down.len() == 2 {
                    if let Doing::Drags(b) = self.doing {
                        out.push(self.button(self.at, b, false));
                    }
                    let (a, b) = (self.down[0].1, self.down[1].1);
                    self.at = a + (b - a) / 2.0;
                    self.doing = Doing::Two { middle: self.at, apart: a.distance(b).max(20.0) };
                    out.push(Event::PointerMoved(self.at));
                }
            }
            Phase::Move => {
                let Some(f) = self.down.iter_mut().find(|f| f.0 == t.finger) else { return came };
                let was = std::mem::replace(&mut f.1, t.at);
                if first {
                    self.trail.push((t.time, t.at));
                    if self.trail.len() > 24 && matches!(self.doing, Doing::Scrolls) {
                        self.trail.remove(0);
                    }
                }
                let far = first && self.from.distance(t.at) > NEAR;
                match self.doing {
                    Doing::Waits { .. } if first && (far || drags && !self.held.right && !self.held.lead) => {
                        if self.held.right || self.held.lead || drags {
                            if !far && was == t.at {
                                return came;
                            }
                            let b = if self.held.right { PointerButton::Secondary } else { PointerButton::Primary };
                            self.doing = Doing::Drags(b);
                            out.push(self.button(self.from, b, true));
                            // Nothing of the way so far is lost.
                            out.extend(self.trail.iter().skip(1).map(|p| Event::PointerMoved(p.1)));
                            self.at = t.at;
                        } else {
                            self.doing = Doing::Scrolls;
                            out.push(self.wheel(t.at - self.from));
                        }
                    }
                    Doing::Long if far => {
                        let b = if self.held.right && self.held.lead { PointerButton::Secondary } else { PointerButton::Primary };
                        self.doing = Doing::Drags(b);
                        self.at = t.at;
                        out.extend([self.button(self.from, b, true), Event::PointerMoved(t.at)]);
                    }
                    Doing::Drags(_) if first => {
                        self.at = t.at;
                        out.push(Event::PointerMoved(t.at));
                    }
                    Doing::Scrolls if first => out.push(self.wheel(t.at - was)),
                    Doing::Two { middle, apart } if self.down.len() >= 2 => {
                        let (a, b) = (self.down[0].1, self.down[1].1);
                        let (m, d) = (a + (b - a) / 2.0, a.distance(b).max(20.0));
                        if m != middle {
                            out.push(self.wheel(m - middle));
                        }
                        if (d / apart - 1.0).abs() > 0.002 {
                            out.push(Event::Zoom(d / apart));
                        }
                        self.doing = Doing::Two { middle: m, apart: d };
                    }
                    _ => {}
                }
            }
            Phase::Up | Phase::Lost => {
                if !self.down.iter().any(|f| f.0 == t.finger) {
                    return came;
                }
                self.down.retain(|f| f.0 != t.finger);
                let lost = t.phase == Phase::Lost;
                match self.doing {
                    Doing::Waits { .. } if !lost => self.click(if self.held.right { PointerButton::Secondary } else { PointerButton::Primary }, out),
                    Doing::Long if !lost => self.click(PointerButton::Secondary, out),
                    Doing::Drags(b) if first => {
                        if !lost {
                            out.push(Event::PointerMoved(t.at));
                        }
                        self.at = t.at;
                        self.later.push(self.button(t.at, b, false));
                    }
                    Doing::Scrolls if first && !lost => {
                        // As fast as it was in the last tenth of a second.
                        let from = self.trail.iter().find(|p| p.0 > t.time - 0.1).copied().unwrap_or((t.time, t.at));
                        let time = (t.time - from.0) as f32;
                        self.glide = if time > 0.008 { (t.at - from.1) / time } else { Vec2::ZERO };
                    }
                    _ => {}
                }
                self.doing = if self.down.is_empty() { Doing::Nothing } else { Doing::Over };
                if self.down.is_empty() {
                    came.done = true;
                    if self.held.mods != Modifiers::default() {
                        self.later.push(Event::ModifiersChanged(Modifiers::default()));
                    }
                }
            }
        }
        came
    }

    /// Before each picture: what is due by now. When the next one is wanted, in seconds.
    pub fn tick(&mut self, now: f64, out: &mut Vec<Event>) -> (Came, Option<f64>) {
        let mut came = Came::default();
        let after = (now - self.last).clamp(0.0, 0.05) as f32;
        self.last = now;
        let mut next = None;
        if let Doing::Waits { since } = self.doing {
            if now - since >= LONG {
                self.doing = Doing::Long;
                came.buzz = true;
            } else {
                next = Some(LONG - (now - since));
            }
        }
        if self.glide != Vec2::ZERO {
            out.push(self.wheel(self.glide * after));
            self.glide *= 0.5f32.powf(after / 0.24);
            if self.glide.length() < 24.0 {
                self.glide = Vec2::ZERO;
            } else {
                next = Some(0.0);
            }
        }
        // Nothing is under a finger that has left.
        if self.there && self.down.is_empty() && self.glide == Vec2::ZERO && self.later.is_empty() {
            if self.rests {
                out.push(Event::PointerGone);
                self.there = false;
            }
            self.rests = !self.rests;
            next = Some(0.0);
        }
        (came, next)
    }

    /// What waits for the picture after this one.
    pub fn later(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.later)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn t(finger: i32, phase: Phase, x: f32, y: f32, time: f64) -> Touch {
        Touch { finger, phase, at: pos2(x, y), time }
    }

    #[test]
    fn a_tap_clicks_and_a_long_touch_is_the_right_button() {
        let (mut f, mut out) = (Fingers::default(), vec![]);
        f.touch(t(0, Phase::Down, 50.0, 50.0, 1.0), Held::default(), false, &mut out);
        assert!(f.touch(t(0, Phase::Up, 52.0, 50.0, 1.1), Held::default(), false, &mut out).done);
        assert!(matches!(out[..], [Event::PointerMoved(_), Event::PointerButton { button: PointerButton::Primary, pressed: true, .. }]), "{out:?}");
        assert!(matches!(f.later()[..], [Event::PointerButton { pressed: false, .. }]));
        out.clear();
        f.touch(t(0, Phase::Down, 50.0, 50.0, 2.0), Held::default(), false, &mut out);
        assert!(!f.tick(2.1, &mut out).0.buzz);
        assert!(f.tick(2.5, &mut out).0.buzz);
        f.touch(t(0, Phase::Up, 50.0, 50.0, 2.6), Held::default(), false, &mut out);
        assert!(matches!(out.last(), Some(Event::PointerButton { button: PointerButton::Secondary, pressed: true, .. })));
    }

    #[test]
    fn a_finger_scrolls_glides_and_drags() {
        let (mut f, mut out) = (Fingers::default(), vec![]);
        let sum = |out: &[Event]| out.iter().filter_map(|e| if let Event::MouseWheel { delta, .. } = e { Some(delta.y) } else { None }).sum::<f32>();
        f.touch(t(0, Phase::Down, 50.0, 300.0, 1.0), Held::default(), false, &mut out);
        for i in 1..=10 {
            f.touch(t(0, Phase::Move, 50.0, 300.0 - 10.0 * i as f32, 1.0 + 0.01 * i as f64), Held::default(), false, &mut out);
        }
        f.touch(t(0, Phase::Up, 50.0, 200.0, 1.105), Held::default(), false, &mut out);
        assert_eq!(sum(&out), -100.0);
        out.clear();
        let mut now = 1.11;
        f.last = 1.1;
        while f.tick(now, &mut out).1.is_some() {
            now += 0.016;
        }
        assert!((-450.0..-150.0).contains(&sum(&out)) && now < 3.5, "glides {} until {now}", sum(&out));
        // What takes drags gets them from where the finger came down, and nothing of the way is lost.
        out.clear();
        f.touch(t(3, Phase::Down, 10.0, 10.0, 5.0), Held::default(), true, &mut out);
        f.touch(t(3, Phase::Move, 13.0, 10.0, 5.01), Held::default(), true, &mut out);
        f.touch(t(3, Phase::Move, 40.0, 10.0, 5.02), Held::default(), true, &mut out);
        f.touch(t(3, Phase::Up, 41.0, 10.0, 5.03), Held::default(), true, &mut out);
        assert!(matches!(out[1], Event::PointerButton { pos, pressed: true, .. } if pos == pos2(10.0, 10.0)), "{out:?}");
        assert_eq!(out.iter().filter(|e| matches!(e, Event::PointerMoved(_))).count(), 4);
        // Two fingers zoom.
        out.clear();
        f.touch(t(0, Phase::Down, 100.0, 100.0, 7.0), Held::default(), false, &mut out);
        f.touch(t(1, Phase::Down, 200.0, 100.0, 7.01), Held::default(), false, &mut out);
        f.touch(t(1, Phase::Move, 300.0, 100.0, 7.02), Held::default(), false, &mut out);
        assert!(out.iter().any(|e| matches!(e, Event::Zoom(z) if (*z - 2.0).abs() < 0.01)), "{out:?}");
    }

    #[test]
    fn rm_and_modifiers_change_the_next_gesture() {
        let (mut f, mut out) = (Fingers::default(), vec![]);
        let held = Held { mods: Modifiers::CTRL, right: true, lead: false };
        f.touch(t(0, Phase::Down, 50.0, 50.0, 1.0), held, false, &mut out);
        f.touch(t(0, Phase::Move, 90.0, 50.0, 1.1), held, false, &mut out);
        f.touch(t(0, Phase::Up, 90.0, 50.0, 1.2), held, false, &mut out);
        assert!(matches!(out[0], Event::ModifiersChanged(m) if m.ctrl));
        assert!(out.iter().any(|e| matches!(e, Event::PointerButton { button: PointerButton::Secondary, modifiers, .. } if modifiers.ctrl)));
        assert!(matches!(f.later().last(), Some(Event::ModifiersChanged(m)) if !m.ctrl));
        // With a key that leads, what would scroll drags.
        out.clear();
        let held = Held { lead: true, ..Default::default() };
        f.touch(t(0, Phase::Down, 50.0, 50.0, 2.0), held, false, &mut out);
        f.touch(t(0, Phase::Move, 50.0, 90.0, 2.1), held, false, &mut out);
        assert!(matches!(out[1], Event::PointerButton { button: PointerButton::Primary, pressed: true, .. }), "{out:?}");
    }
}
