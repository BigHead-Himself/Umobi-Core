import { Tsb } from './tsb.js';
const $ = id => document.getElementById(id);
const MODS = ['Rm', 'Ctrl', 'Shift', 'Alt', 'Tab', 'Caps'];
const shelf = $('shelf'), tiles = $('tiles'), pad = $('pad'), say = $('say'), stage = $('stage'), area = $('area');
for (const m of MODS) { const b = document.createElement('div'); b.className = 'm'; b.dataset.mod = m; b.textContent = m; shelf.append(b); }
for (let i = 1; i <= 20; i++) { const d = document.createElement('div'); d.className = 't'; d.dataset.i = i; d.textContent = i; tiles.append(d); }
const log = []; window.log = log;                         // read by the automatic tests
const note = o => { log.push({ at: Math.round(performance.now()), ...o }); if (log.length > 4000) log.shift(); };
const line = s => { say.innerHTML = s; };

// ---- what each gesture does in Free
let last = 1, scale = 1, stroke = null;
const tile = i => tiles.children[i - 1];
const which = m => (m.length ? m.join('+') + ' + ' : '');
function act(a) {
  note(a);
  if (trial.on) return trial.act(a);
  $('menu').style.display = 'none';
  const zoom = a.mods.includes('Tab') ? 'a stak' : a.mods.includes('Caps') ? 'a canvas' : null;
  if (a.kind === 'tap' && a.target && a.target !== 'pad') {
    const i = +a.target, sel = [...tiles.children].filter(t => t.classList.contains('sel')).map(t => +t.dataset.i);
    if (a.mods.includes('Rm')) { const m = $('menu'); m.style.display = 'block'; m.style.left = Math.min(a.x, innerWidth - 110) + 'px'; m.style.top = Math.min(a.y, innerHeight - 130) + 'px'; }
    else if (a.mods.includes('Ctrl')) tile(i).classList.toggle('sel');
    else { for (const t of tiles.children) t.classList.remove('sel'); if (a.mods.includes('Shift')) for (let k = Math.min(last, i); k <= Math.max(last, i); k++) tile(k).classList.add('sel'); else tile(i).classList.add('sel'); }
    if (!a.mods.includes('Shift')) last = i;
    line(`<b>${which(a.mods)}tap on ${i}</b>${a.how === 'slide' ? ' (one finger, slid from the button)' : ''}\nselected before: ${sel.join(' ') || 'none'}`);
  } else if (a.kind === 'long') line(`<b>${which(a.mods)}long press on ${a.target}</b>`);
  else if (a.kind === 'tap2') line(`<b>${which(a.mods)}tap with two fingers</b>`);
  else if (a.kind === 'drag' || a.kind === 'pinch') {
    if (a.phase === 'start') stroke = { x: a.x, y: a.y, zoom, d: null, s: 1 };
    if (!stroke) return;
    if (a.phase === 'move') { stroke.lx = a.x; stroke.ly = a.y; }
    if (zoom && stroke.zoom) {
      const f = [...tsb.fingers.values()].filter(f => !f.mod);
      const d = f.length > 1 ? Math.hypot(f[0].x - f[1].x, f[0].y - f[1].y) : null;
      if (d) { stroke.d ??= d; stroke.s = d / stroke.d; } else if (a.kind === 'drag') stroke.s = Math.exp((stroke.y - (stroke.ly ?? stroke.y)) / 220);
      scale = Math.max(.25, Math.min(1.6, stroke.s)); area.style.transform = `scale(${scale})`;
      line(`<b>${a.mods.join('+')} + ${a.kind}</b>: zooming ${scale < 1 ? 'out to ' + zoom : 'in'}, ${Math.round(scale * 100)} %`);
    } else if (stroke.lx !== undefined) { draw(a.mods); line(`<b>${which(a.mods)}${a.kind}</b>${a.mods.includes('Shift') ? ': straight' : ''}`); }
    if (a.phase === 'end' || a.phase === 'cancel') { if (scale !== 1) { area.style.transition = 'transform .2s'; area.style.transform = ''; setTimeout(() => area.style.transition = '', 220); scale = 1; } stroke = null; }
  }
}
function draw(mods) {                                      // Shift keeps it straight, Alt draws from the middle, live
  const r = pad.getBoundingClientRect(), c = pad.getContext('2d');
  if (pad.width !== Math.round(r.width)) { pad.width = r.width; pad.height = r.height; }
  let dx = stroke.lx - stroke.x, dy = stroke.ly - stroke.y;
  if (mods.includes('Shift')) { const a = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * Math.PI / 4, l = Math.hypot(dx, dy); dx = Math.cos(a) * l; dy = Math.sin(a) * l; }
  const x = stroke.x - r.left, y = stroke.y - r.top, k = mods.includes('Alt') ? 1 : 0;
  c.clearRect(0, 0, pad.width, pad.height); c.lineWidth = 3; c.strokeStyle = '#46d9b4'; c.setLineDash(mods.includes('Ctrl') ? [8, 6] : []);
  c.beginPath(); c.moveTo(x - dx * k, y - dy * k); c.lineTo(x + dx, y + dy); c.stroke();
}

// ---- the trial: which edge and which way are fast and exact with real fingers
const trial = {
  on: false, runs: JSON.parse(localStorage.getItem('tsb-trial') || '[]'), queue: [], left: 0,
  start(queue) { this.queue = queue; this.on = true; document.body.classList.add('trial'); $('trial').classList.add('on'); $('free').classList.remove('on'); this.block(); },
  stop() { this.on = false; document.body.classList.remove('trial'); $('trial').classList.remove('on'); $('free').classList.add('on'); for (const t of tiles.children) t.classList.remove('goal'); this.want = null; paint(); },
  block() {
    const b = this.queue.shift(); if (!b) { this.stop(); results(); save(); return; }
    $('edge').value = b.edge; $('how').value = b.how; layout(); this.b = b; this.left = 8; this.next();
  },
  next() {
    for (const t of tiles.children) t.classList.remove('goal');
    if (!this.left--) return this.block();
    const i = 1 + Math.floor(Math.random() * 20), mod = ['Ctrl', 'Shift', 'Rm', 'Alt'][Math.floor(Math.random() * 4)];
    this.want = { i, mod, t: performance.now(), wrong: 0 }; tile(i).classList.add('goal'); tile(i).textContent = mod;
    line(`<b>${{ hold: `Hold ${mod} with one finger, tap the green tile with another`, tap: `Tap ${mod}, then tap the green tile`, slide: `Put a finger on ${mod} and slide it onto the green tile` }[this.b.how]}</b>\n${this.b.edge} edge, ${this.left + 1} to go`);
  },
  act(a) {
    const w = this.want; if (!w || a.kind !== 'tap') return;
    const right = +a.target === w.i && a.mods.length === 1 && a.mods[0] === w.mod;
    const how = a.how === 'slide' ? 'slide' : this.holding ? 'hold' : 'tap';
    if (!right || how !== this.b.how) { w.wrong++; w.why = !right ? `${which(a.mods)}${a.target}` : how; return; }
    this.runs.push({ edge: this.b.edge, align: $('align').value, size: +$('size').value, how, mod: w.mod, i: w.i, ms: Math.round(performance.now() - w.t), wrong: w.wrong, why: w.why, lead: this.lead, overlap: this.overlap });
    tile(w.i).textContent = w.i; localStorage.setItem('tsb-trial', JSON.stringify(this.runs)); this.next();
  }
};
function results() {
  const med = a => a.length ? a.sort((x, y) => x - y)[a.length >> 1] : null;
  const rows = ['left', 'right', 'bottom', 'top'].map(e => `<tr><th>${e}</th>` + ['hold', 'tap', 'slide'].map(h => { const r = trial.runs.filter(x => x.edge === e && x.how === h); return `<td>${r.length ? `${(med(r.map(x => x.ms)) / 1000).toFixed(2)} s, ${r.filter(x => x.wrong).length} of ${r.length} wrong at first` : '-'}</td>`; }).join('') + '</tr>').join('');
  $('results').innerHTML = `<h3>Trial</h3><p>Median time from the target showing up to the right tap.</p><table><tr><th></th><th>hold and tap</th><th>tap, then tap</th><th>slide</th></tr>${rows}</table><p>${trial.runs.length} taps so far, saved on this device.</p><p><button id="close">Close</button> <button id="clear">Clear</button></p>`;
  $('results').style.display = 'block'; $('close').onclick = () => $('results').style.display = 'none'; $('clear').onclick = () => { trial.runs = []; localStorage.removeItem('tsb-trial'); results(); };
}
function save() { const d = JSON.stringify({ ua: navigator.userAgent, w: innerWidth, h: innerHeight, dpr: devicePixelRatio, runs: trial.runs }); if (window.Lab?.save) window.Lab.save('tsb-trial.json', d); else fetch('save', { method: 'POST', body: d }).catch(() => {}); }

// ---- fingers
const tsb = new Tsb(act); window.tsb = tsb;
const paint = () => { for (const b of shelf.children) { const s = tsb.state(b.dataset.mod); b.classList.toggle('held', s === 'held'); b.classList.toggle('armed', s === 'armed'); b.classList.toggle('pinned', pinned.has(b.dataset.mod)); } };
const pinned = new Map();                                  // PC: right-click puts finger 1 down on a button and keeps it there
const at = (x, y) => { const e = document.elementFromPoint(x, y); return e?.closest('#shelf') ? 'shelf' : e?.closest('.t')?.dataset.i || (e?.closest('#pad') ? 'pad' : e?.closest('#stage') ? 'gap' : null); };
let modDown = 0, tapDown = 0;
stage.addEventListener('pointerdown', e => {
  e.preventDefault(); const t = e.timeStamp, b = e.target.closest('.m');
  if (e.pointerType === 'mouse' && e.button === 2) {
    if (b) { const m = b.dataset.mod, id = 'pin-' + m; if (pinned.has(m)) { pinned.delete(m); tsb.up(id, t); } else { pinned.set(m, id); tsb.down(id, t, { mod: m, x: e.clientX, y: e.clientY }); } note({ raw: 'pin', mod: m }); paint(); }
    return;
  }
  if (e.target.hasPointerCapture?.(e.pointerId)) e.target.releasePointerCapture(e.pointerId);
  note({ raw: 'down', id: e.pointerId, on: b?.dataset.mod || at(e.clientX, e.clientY), t: Math.round(t), lag: Math.round(performance.now() - t) });
  if (b) { modDown = t; tsb.down(e.pointerId, t, { mod: b.dataset.mod, x: e.clientX, y: e.clientY }); }
  else { const w = at(e.clientX, e.clientY); if (w === 'shelf') return; tapDown = t; trial.holding = tsb.held().size > 0; trial.lead = Math.round(t - modDown); tsb.down(e.pointerId, t, { x: e.clientX, y: e.clientY, target: w }); }
  paint();
});
stage.addEventListener('pointermove', e => { if (e.pointerType === 'mouse' && !e.buttons) return; tsb.move(e.pointerId, e.timeStamp, e.clientX, e.clientY, at(e.clientX, e.clientY)); });
const lift = e => {
  if (e.pointerType === 'mouse' && e.button === 2) return;
  const f = tsb.fingers.get(e.pointerId); if (f?.mod) trial.overlap = Math.round(e.timeStamp - tapDown);
  note({ raw: 'up', id: e.pointerId, t: Math.round(e.timeStamp) });
  if (tsb.held().size) trial.holding = true;
  tsb.up(e.pointerId, e.timeStamp, at(e.clientX, e.clientY)); paint();
};
stage.addEventListener('pointerup', lift);
stage.addEventListener('pointercancel', e => { note({ raw: 'cancel', id: e.pointerId, t: Math.round(e.timeStamp) }); tsb.cancel(e.timeStamp); pinned.clear(); paint(); line('<b>The system took the touch away</b> (a swipe from the edge?): everything off'); });
addEventListener('contextmenu', e => e.preventDefault());
addEventListener('blur', () => { tsb.cancel(performance.now()); pinned.clear(); paint(); });
setInterval(() => tsb.tick(performance.now()), 30);

// ---- settings
function layout() { shelf.dataset.edge = $('edge').value; shelf.dataset.align = $('align').value; document.documentElement.style.setProperty('--b', $('size').value + 'px'); localStorage.setItem('tsb-set', JSON.stringify([$('edge').value, $('align').value, $('how').value, $('size').value])); requestAnimationFrame(() => { const a = shelf.firstElementChild.getBoundingClientRect(), z = shelf.lastElementChild.getBoundingClientRect(); window.Lab?.shelf?.(a.x, a.y, z.right - a.x, z.bottom - a.y); }); }
try { const s = JSON.parse(localStorage.getItem('tsb-set')); if (s) [$('edge').value, $('align').value, $('how').value, $('size').value] = s; } catch {}
const q = new URLSearchParams(location.search); if (q.get('edge')) $('edge').value = q.get('edge');
for (const id of ['edge', 'align', 'size']) $(id).onchange = layout;
$('free').onclick = () => trial.stop();
$('trial').onclick = () => trial.start([{ edge: $('edge').value, how: $('how').value }]);
$('all').onclick = () => trial.start(['left', 'right', 'bottom', 'top'].flatMap(edge => ['hold', 'tap', 'slide'].map(how => ({ edge, how }))));
$('show').onclick = results;
layout(); paint(); addEventListener('resize', layout);
line(matchMedia('(pointer:fine)').matches ? 'Right-click a button to keep finger 1 on it; the left button is finger 2. Right-click again to lift finger 1.' : `This screen reports ${navigator.maxTouchPoints} fingers. Hold a button and tap, or tap it and then tap.`);
