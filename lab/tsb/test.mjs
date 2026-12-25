// node test.mjs : runs cases.json against tsb.js
import fs from 'node:fs';
import { Tsb } from './tsb.js';
const cases = JSON.parse(fs.readFileSync(new URL('cases.json', import.meta.url), 'utf8'));
const MODS = new Set(['Rm', 'Alt', 'Shift', 'Ctrl', 'Tab', 'CapsLock']);
export function runCase(c) {
  const got = [], at = new Map();
  const t = new Tsb(a => got.push([a.kind, a.phase || a.target, a.mods.join('+')].filter(Boolean).join(' ')));
  for (const [what, id, time, x, y, target] of c.do) {
    if (what === 'down') { at.set(id, [100, 100]); t.down(id, time, MODS.has(x) ? { mod: x, x: 100, y: 100 } : { x: 100, y: 100, target: x }); }
    if (what === 'move') t.move(id, time, 100 + x, 100 + y, target);
    if (what === 'up') t.up(id, time, x);
    if (what === 'cancel') t.cancel(time);
    if (what === 'tick') t.tick(time);
  }
  return { got, ok: JSON.stringify(got) === JSON.stringify(c.want), left: [...t.armed, ...t.held()] };
}
if (process.argv[1]?.endsWith('test.mjs')) {
  let bad = 0;
  for (const c of cases) { const r = runCase(c); const ok = r.ok && !r.left.length; bad += !ok; console.log(ok ? 'ok  ' : 'BAD ', c.name, ok ? '' : '\n     got  ' + JSON.stringify(r.got) + '\n     want ' + JSON.stringify(c.want) + ' left on: ' + r.left); }
  console.log(cases.length - bad, 'of', cases.length, 'cases right'); process.exit(bad ? 1 : 0);
}
