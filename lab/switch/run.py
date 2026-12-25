"""python lab/switch/run.py <serial> <way,way..> <theme,theme..> <cold,warm> [--back finish|start] [--keep folder]
Records the screen while A hands over to B, then looks at every picture of the recording:
who drew it (the square in the middle), whether anything else was on the screen, and how long it stood still
(the green line passes the same place in both apps at the same time)."""
import argparse, os, re, subprocess, sys, time, tempfile
import av, numpy as np
import pathlib; sys.path.insert(0, str(pathlib.Path(__file__).parents[2] / 'tools')); from adb import ADB
a = argparse.ArgumentParser(); a.add_argument('serial'); a.add_argument('ways'); a.add_argument('themes'); a.add_argument('states'); a.add_argument('--back', choices=['finish', 'start']); a.add_argument('--keep'); a = a.parse_args()
def sh(c, **k): return subprocess.run([ADB, '-s', a.serial, 'shell', c], capture_output=True, text=True, **k).stdout.replace('\r', '')
w, h = map(int, re.search(r'size: (\d+)x(\d+)', sh('wm size')).groups()); EMU = a.serial.startswith('emu'); SIZE = f'{w // 2 // 8 * 8}x{h // 2 // 8 * 8}'
def pictures(path):
    """(time in ms, picture) of a recording, cut to a small grey-free array"""
    with av.open(path) as f:
        for p in f.decode(video=0): yield float(p.pts * p.time_base) * 1000, p.to_ndarray(format='rgb24')
def look(im):
    h, w, _ = im.shape; m = lambda x0, y0, x1, y1: im[int(h * y0):int(h * y1), int(w * x0):int(w * x1)].reshape(-1, 3).mean(0)
    sq = m(.45, .48, .55, .54); red = sq[0] > 150 and sq[1] < 70 and sq[2] < 70; blue = sq[2] > 150 and sq[0] < 80 and sq[1] < 80
    # At z = 1 the page fills the screen: paper at the sides, the violet bar on top.
    full = all(np.abs(m(*r) - np.array(c)).max() < 24 for r, c in (((.01, .60, .05, .90), (240, 235, 224)), ((.95, .20, .99, .90), (240, 235, 224)), ((.10, .02, .30, .06), (123, 79, 208)), ((.05, .42, .35, .44), (240, 235, 224))))
    strip = im[int(h * .94):int(h * .975)].astype(int); green = (strip[..., 1] - strip[..., 0] > 60) & (strip[..., 1] - strip[..., 2] > 25); xs = np.nonzero(green.mean(0) > .5)[0]
    return ('A' if red else 'B' if blue else '-') + (' full' if full else ''), (xs.mean() / w * 1000 if len(xs) else None)
def one(way, theme, state):
    sh('am force-stop app.umobi.lab.a; am force-stop app.umobi.lab.b; logcat -c; input keyevent KEYCODE_HOME')
    if state != 'cold': sh(f'am start -W -n app.umobi.lab.b/app.umobi.lab.{theme}; input keyevent KEYCODE_HOME'); time.sleep(1.0)
    # The recording starts when A is on the screen, so nothing else of the phone gets into it.
    sh(f'am start -W -n app.umobi.lab.a/app.umobi.lab.{theme} --es way {way} --es to {theme} --ez back {"true" if a.back else "false"} --es how {a.back or "none"} --ei wait {4000 if EMU else 2200}')
    for _ in range(20):
        if 'app.umobi.lab.a' in sh('dumpsys window | grep mCurrentFocus'): break
        time.sleep(.1)
    else: return f'{way:6}{theme:10}{state:5} A is not on the screen'
    subprocess.run([ADB, '-s', a.serial, 'shell', f'screenrecord --bit-rate 12000000 --size {SIZE} --time-limit {(5 if a.back else 4) + 4 * EMU} /data/local/tmp/sw.mp4'], capture_output=True)
    d = a.keep or tempfile.gettempdir(); os.makedirs(d, exist_ok=True); f = f'{d}/{a.serial[:4]}-{way}-{theme}-{state}{"-back-" + a.back if a.back else ""}.mp4'
    subprocess.run([ADB, '-s', a.serial, 'pull', '/data/local/tmp/sw.mp4', f], capture_output=True); sh('rm /data/local/tmp/sw.mp4; am force-stop app.umobi.lab.a; am force-stop app.umobi.lab.b')
    ps = [(t, *look(im)) for t, im in pictures(f)]
    log = {}
    for l in sh('logcat -d -s SWITCH').splitlines():
        m = re.search(r'SWITCH\s*: (\w) (.*) (\d+)$', l)
        if m and (m[1] == 'A' or 'A startActivity' in log): log.setdefault(m[1] + ' ' + re.sub(r', task \d+,', '', m[2]), int(m[3]))
    s = log.get('A startActivity', 0); first = log.get('B first picture', 0) - s
    # From A's first full picture to B's: what else was on the screen, and the longest time without a new picture.
    i0 = next((i for i, x in enumerate(ps) if x[1] == 'A full'), None); i1 = next((i for i, x in enumerate(ps) if x[1] == 'B full' and (i0 is None or i > i0)), None)
    if way == 'grow': i0 = next((i for i, x in enumerate(ps) if x[1].startswith('A')), None)
    if i0 is None or i1 is None: return f'{way:6}{theme:10}{state:5} not seen: {sorted({x[1] for x in ps})}, first picture after {first} ms'
    between = [x for x in ps[i0:i1 + 1]]; odd = [x for x in between if x[1] not in ('A full', 'B full')] if way != 'grow' else [x for x in between if x[1] == '-']
    odd_ms = sum(ps[ps.index(x) + 1][0] - x[0] for x in odd); lines = [x for x in ps[max(0, i0 - 2):i1 + 4] if x[2] is not None]
    still = max(((b[2] - c[2]) % 1000 for c, b in zip(lines, lines[1:]) if (b[2] - c[2]) % 1000 < 990), default=0)
    r = f'{way:6}{theme:10}{state:5} B drew after {first:4} ms; recording: {len(odd):2} other pictures ({odd_ms:4.0f} ms), stood still {still:4.0f} ms'
    if a.back:
        j = next((i for i, x in enumerate(ps) if i > i1 and x[1] == 'A full'), None); seq = [x for x in ps[i1:j + 1]] if j else []
        bad = [x for x in seq if x[1] not in ('A full', 'B full')]; ls = [x for x in ps[i1:(j or i1) + 4] if x[2] is not None]; st = max(((y[2] - x[2]) % 1000 for x, y in zip(ls, ls[1:]) if (y[2] - x[2]) % 1000 < 990), default=0)
        r += f'; back by {a.back}: {"not seen" if j is None else f"{len(bad)} other pictures, stood still {st:.0f} ms"}'
    return r
for way in a.ways.split(','):
    for theme in a.themes.split(','):
        for state in a.states.split(','): print(one(way, theme, state), flush=True)
