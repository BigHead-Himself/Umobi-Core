// node lab/tsb/device_test.mjs <serial> [gestures|edges] [folder for pictures] : the ⋅tsb app with real multi-touch events.
//   gestures  the ways to use a modifier, and how long a touch takes to reach the page
//   edges     a finger that holds a button at the screen's edge and drifts inwards: does the system take it as "back" or "home"?
import { Device, sleep } from '../device.mjs';
const [serial, what = 'gestures', out] = process.argv.slice(2), PKG = 'app.umobi.lab.tsb';
const d = new Device(serial, serial.startsWith('emulator') ? 9341 : 9342); let bad = 0;
const check = (name, got, want) => { const ok = JSON.stringify(got) === JSON.stringify(want); bad += !ok; console.log(ok ? 'ok  ' : 'BAD ', name, ok ? '' : `\n     got  ${JSON.stringify(got)}\n     want ${JSON.stringify(want)}`); };
const med = a => a.sort((x, y) => x - y)[a.length >> 1];
async function open(extras = '') {
  d.ws?.close(); d.ws = null; d.sh(`am force-stop ${PKG}; am start -W -n ${PKG}/app.umobi.lab.TsbActivity ${extras}`); await d.web(PKG);
  for (let k = 0; k < 40 && !(await d.js("!!window.tsb&&document.querySelectorAll('.t').length===20")); k++) await sleep(100);
  await d.js("localStorage.clear()"); await sleep(400); place = JSON.parse(await d.js('Lab.place()')); dpr = await d.js('devicePixelRatio');
}
let place, dpr;
const mid = async s => { const [x, y] = JSON.parse(await d.js(`(()=>{const r=document.querySelector(${JSON.stringify(s)}).getBoundingClientRect();return JSON.stringify([r.x+r.width/2,r.y+r.height/2])})()`)); return [Math.round(place.x + x * dpr), Math.round(place.y + y * dpr)]; };
const M = m => mid(`.m[data-mod=${m}]`), T = i => mid(`.t[data-i="${i}"]`);
const acts = async () => { await sleep(120); return JSON.parse(await d.js("JSON.stringify(log.splice(0))")); };
const kinds = l => l.filter(a => a.kind).map(a => [a.kind, a.phase || a.target, a.mods.join('+')].filter(Boolean).join(' ')).filter((x, i, l) => x !== l[i - 1] || !x.includes('move'));
const run = async (name, steps, want) => { await acts(); await d.put(steps); const l = await acts(); check(name, kinds(l), want); return l; };

await open(); await d.fingers(PKG);
if (what === 'gestures') {
console.log(serial, JSON.stringify(place), 'dpr', dpr, 'fingers', await d.js('navigator.maxTouchPoints'));
let [c, sh, tab, t7, t9, t3, t6, t15, pad] = [await M('Ctrl'), await M('Shift'), await M('Tab'), await T(7), await T(9), await T(3), await T(6), await T(15), await mid('#pad')];
const lag = [];
let l = await run('hold and tap, twice, then a plain tap', `d1,${c} s150 d2,${t7} s50 u2 s80 d2,${t9} s50 u2 s60 u1 s80 d2,${t3} s50 u2`, ['tap 7 Ctrl', 'tap 9 Ctrl', 'tap 3']); lag.push(...l.filter(x => x.raw === 'down').map(x => x.lag));
if (out) { await d.put(`d1,${c} s300`); await d.shot(`${out}/tsb-${serial}.png`); await d.put('u1 s100'); await d.put(`d2,${t3} s500 u2`); await acts(); }
await run('the modifier let go first', `d1,${c} s60 d2,${t7} s40 u1 s60 u2 s80 d2,${t3} s50 u2`, ['tap 7 Ctrl', 'tap 3']);
await run('the modifier pressed 30 ms late', `d2,${t7} s30 d1,${c} s50 u2 s40 u1 s80 d2,${t3} s50 u2`, ['tap 7 Ctrl', 'tap 3']);
await run('both fingers land in the same event burst', `d1,${c} d2,${t7} s50 u2 u1 s80 d2,${t3} s50 u2`, ['tap 7 Ctrl', 'tap 3']);
await run('tap, then tap', `d1,${c} s60 u1 s250 d2,${t7} s50 u2 s80 d2,${t3} s50 u2`, ['tap 7 Ctrl', 'tap 3']);
await run('two held, a third finger taps', `d1,${c} d3,${sh} s100 d2,${t7} s50 u2 s50 u1 u3 s80 d2,${t3} s50 u2`, ['tap 7 Ctrl+Shift', 'tap 3']);
await run('slide from the button to the target', `d1,${sh} s40 m1,${t6},180 s30 u1 s80 d2,${t3} s50 u2`, ['tap 6 Shift', 'tap 3']);
await run('a drag follows Shift live', `d2,${pad} s20 m2,${pad[0] + 90},${pad[1] + 9},120 d1,${sh} s40 m2,${pad[0] + 150},${pad[1] + 20},120 u1 s40 m2,${pad[0] + 170},${pad[1] + 30},60 u2`, ['drag start', 'drag move', 'drag mods Shift', 'drag move Shift', 'drag mods', 'drag move', 'drag end']);
await run('Tab + pinch', `d1,${tab} s80 d2,${t6} d3,${t15} s20 m2,${t6[0]},${t6[1] + 100},120 m3,${t15[0]},${t15[1] - 100},120 u2 s20 u3 s40 u1`, ['pinch start Tab', 'pinch move Tab', 'pinch end Tab']);
await run('long press with Ctrl held', `d1,${c} s60 d2,${t7} s700 u2 s40 u1`, ['long 7 Ctrl']);
// Ten quick rounds: hold with one finger, tap with the other, 60 ms apart.
{ let s = `d1,${c} s60 `; for (let k = 0; k < 10; k++) s += `d2,${k % 2 ? t7 : t9} s30 u2 s30 `; await acts(); await d.put(s + 'u1'); const got = kinds(await acts()); check('ten taps in 0.6 s while holding', [got.length, new Set(got).size], [10, 2]); }
console.log('     from the touch to the page:', med(lag), 'ms (median of', lag.length + ')');
} else {
  const boxes = async () => JSON.parse(await d.js("JSON.stringify([...document.querySelectorAll('.m')].map(b=>{const r=b.getBoundingClientRect();return [b.dataset.mod,r.x,r.y,r.width,r.height]}))"));
  console.log(serial, 'navigation mode', d.sh('settings get secure navigation_mode').trim(), JSON.stringify(place.insets));
  for (const edge of (process.env.EDGES || 'left,right,bottom').split(',')) for (const [name, extras] of [['not asked', '--ez exclude false'], ['asked for', '--ez exclude true'], ['asked for, system bars hidden', '--ez exclude true --ez full true']].slice(+(process.env.FROM || 0))) {
    const res = [];
    for (let i = 0; i < 6; i++) {
      if (!i || !d.focus()?.startsWith(PKG)) await open(`--es edge ${edge} ${extras}`);
      // The finger lands on the outer fifth of the button, as a thumb often does, and drifts 60 dp inwards.
      const [m, x, y, w, h] = (await boxes())[i], s = v => Math.round(v * dpr);
      const [fx, fy] = edge === 'left' ? [x + w * .2, y + h / 2] : edge === 'right' ? [x + w * .8, y + h / 2] : [x + w / 2, y + h * .8], [tx, ty] = edge === 'left' ? [60, 4] : edge === 'right' ? [-60, 4] : [3, -60];
      const t = await T(10); await acts();
      await d.put(`d1,${place.x + s(fx)},${place.y + s(fy)} s50 m1,${place.x + s(fx + tx)},${place.y + s(fy + ty)},130 s60`);
      if (d.focus()?.startsWith(PKG)) await d.put(`d2,${t} s50 u2 s40`); await d.put('u1 s300').catch(() => {});
      let l = []; try { l = await acts(); } catch {} const k = kinds(l).join(', ');
      res.push(`${m} ${k === 'tap 10 ' + m ? 'ok' : l.some(x => x.raw === 'cancel') ? 'taken by the system' : k || 'lost'}`);
    }
    console.log(`${edge}, exclusion ${name}: ${res.join('; ')}`);
  }
}
d.sh(`am force-stop ${PKG}`); d.close(); console.log(bad ? bad + ' wrong' : 'all right'); process.exit(bad ? 1 : 0);
