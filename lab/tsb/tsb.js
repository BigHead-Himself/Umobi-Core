// The rules of the ⋅tsb (touch surface buttons), apart from any drawing, so that
// they can be tested alone and ported to mobiboard (Rust) with the same cases.json.
//
// Two ways to use a modifier button:
//   tap, then tap     a quick tap arms it for the next gesture, then it turns off
//   hold and tap      it applies to every gesture of the other fingers while held
// How they get along:
//   - A button that something was done with while it was held does nothing when it's let go.
//     If nothing was done, a quick release arms it, and a slow one doesn't.
//   - A tap acts when its finger lifts, so any modifier that was down at some moment of the
//     tap counts: also one let go before the finger lifted, and one pressed just after it landed.
//   - A drag starts with the modifiers of that moment, then follows them live, as on a desktop.
//   - An armed modifier lasts for one whole gesture, from the first finger down to the last one up.
//   - A second tap on an armed button turns it off.
//   - If the system takes the touch away (a swipe from the edge, a call), everything turns off.
export class Tsb {
  constructor(act, options = {}) {
    this.act = act;               // act({kind, mods, id, t, ...}) for tap, long, drag, pinch
    this.o = { quick: 350, slop: 10, long: 500, late: true, slide: true, ...options };
    this.fingers = new Map();     // id -> finger on the area, or on a button
    this.armed = new Set();
    this.gesture = null;
  }
  held() { return new Set([...this.fingers.values()].filter(f => f.mod).map(f => f.mod)); }
  state(mod) { return this.held().has(mod) ? 'held' : this.armed.has(mod) ? 'armed' : 'off'; }
  // The modifiers that count right now.
  live() { return new Set([...this.held(), ...(this.gesture ? this.gesture.armed : this.armed)]); }
  use() { for (const f of this.fingers.values()) if (f.mod) f.used = true; }

  down(id, t, at) {               // at = {mod} on a button, {x, y, target} on the area
    if (at.mod) {
      const g = this.gesture;
      const f = { mod: at.mod, t, x: at.x, y: at.y, used: false, wasArmed: this.armed.has(at.mod), wait: g && !g.decided };
      this.fingers.set(id, f);
      if (g) {
        if (g.decided) f.used = true;                       // it changes a drag that is going on
        else if (this.o.late) { g.mods.add(at.mod); f.used = true; }
        if (g.decided) this.emit(g, g.kind, { phase: 'mods', t });
      }
      return;
    }
    if (!this.gesture) this.gesture = { mods: new Set(), armed: new Set(this.armed), ids: new Set(), decided: false, kind: null, target: at.target, t };
    const g = this.gesture;
    g.ids.add(id); g.most = Math.max(g.most || 0, g.ids.size);
    this.fingers.set(id, { x: at.x, y: at.y, x0: at.x, y0: at.y, t, target: at.target });
    for (const m of this.live()) g.mods.add(m);
    this.use();
  }

  move(id, t, x, y, target) {
    const f = this.fingers.get(id); if (!f) return;
    if (f.mod) { f.lx = x; f.ly = y; f.ltarget = target; return; }        // a finger keeps its button when it slides off
    f.x = x; f.y = y; f.ltarget = target;
    const g = this.gesture; if (!g || g.kind === 'long') return;
    if (!g.decided && Math.hypot(x - f.x0, y - f.y0) > this.o.slop) {
      g.decided = true; g.kind = g.ids.size > 1 ? 'pinch' : 'drag';
      this.emit(g, g.kind, { phase: 'start', t, x: f.x0, y: f.y0, mods: [...g.mods] });
    }
    if (g.decided) this.emit(g, g.kind, { phase: 'move', t, x, y });
  }

  up(id, t, target) {
    const f = this.fingers.get(id); if (!f) return;
    this.fingers.delete(id);
    if (f.mod) {
      const slid = this.o.slide && f.ltarget != null && f.ltarget !== 'shelf';
      if (slid && !f.used && !this.gesture) this.act({ kind: 'tap', how: 'slide', mods: [f.mod, ...this.armed].sort(), target: f.ltarget, x: f.lx, y: f.ly, id, t }), this.armed.clear();
      else if (f.used || this.held().has(f.mod)) this.armed.delete(f.mod);
      else if (t - f.t <= this.o.quick && !slid) f.wasArmed ? this.armed.delete(f.mod) : this.armed.add(f.mod);
      else if (!f.wasArmed) this.armed.delete(f.mod);
      if (this.gesture?.decided) this.emit(this.gesture, this.gesture.kind, { phase: 'mods', t });
      return;
    }
    const g = this.gesture; if (!g) return;
    g.ids.delete(id);
    if (!g.decided && !g.ids.size) this.emit(g, g.most > 1 ? 'tap2' : 'tap', { t, x: f.x0, y: f.y0, mods: [...g.mods], target: f.target });
    else if (g.decided && g.kind !== 'long' && !g.ids.size) this.emit(g, g.kind, { phase: 'end', t, x: f.x, y: f.y, target });
    if (!g.ids.size) { for (const m of g.armed) this.armed.delete(m); this.gesture = null; }
  }

  // Call now and then: tells a long press (⋅tsh) while the finger is still down.
  tick(t) {
    const g = this.gesture;
    if (g && !g.decided && g.ids.size === 1 && t - g.t >= this.o.long) {
      const f = this.fingers.get([...g.ids][0]);
      g.decided = true; g.kind = 'long';
      this.emit(g, 'long', { t, x: f.x0, y: f.y0, mods: [...g.mods] });
    }
  }

  cancel(t) {
    if (this.gesture?.decided && this.gesture.kind !== 'long') this.emit(this.gesture, this.gesture.kind, { phase: 'cancel', t });
    this.fingers.clear(); this.armed.clear(); this.gesture = null;
  }

  emit(g, kind, more) {
    const mods = more.mods || [...this.live()];
    this.act({ kind, target: g.target, ...more, mods: mods.sort() });
  }
}
