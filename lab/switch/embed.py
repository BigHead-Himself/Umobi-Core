"""python lab/switch/embed.py <serial> <scale|layout> [n] [folder] [below|top] : A shows B's live page in a box and zooms it.
From a recording: does B's picture keep up with the outline that A draws around it, and how evenly do pictures come?"""
import os, re, subprocess, sys, time, tempfile
import av, numpy as np
import pathlib; sys.path.insert(0, str(pathlib.Path(__file__).parents[2] / 'tools')); from adb import ADB
serial, how = sys.argv[1:3]; n = int(sys.argv[3]) if len(sys.argv) > 3 else 1; d = sys.argv[4] if len(sys.argv) > 4 else tempfile.gettempdir(); os.makedirs(d, exist_ok=True); order = sys.argv[5] if len(sys.argv) > 5 else 'below'
def sh(c): return subprocess.run([ADB, '-s', serial, 'shell', c], capture_output=True, text=True).stdout.replace('\r', '')
sh(f'am force-stop app.umobi.lab.a; am force-stop app.umobi.lab.b; logcat -c; am start -W -n app.umobi.lab.a/app.umobi.lab.Embed --es how {how} --ei n {n} --es order {order}'); time.sleep(.3)
assert 'app.umobi.lab.a' in sh('dumpsys window | grep mCurrentFocus'), 'A is not on the screen'
f = f'{d}/embed-{serial[:4]}-{how}-{n}.mp4'; sh('screenrecord --bit-rate 16000000 --time-limit 5 /data/local/tmp/e.mp4'); subprocess.run([ADB, '-s', serial, 'pull', '/data/local/tmp/e.mp4', f], capture_output=True)
log = [re.search(r'SWITCH\s*: (.*) (\d+)$', l) for l in sh('logcat -d -s SWITCH').splitlines()]; log = [(m[1], int(m[2])) for m in log if m]
t = dict(reversed(log)); print(f"{serial[:4]} {how} x{n}: B's process up {t.get('B bound', 0) - t['A bind']} ms after asking, first picture {t.get('B first picture', 0) - t['A bind']} ms")
if n == 1:
    gaps, last, bar, mem = [], None, [], sh('dumpsys meminfo app.umobi.lab.b | grep "TOTAL PSS"')
    for p in av.open(f).decode(video=0):
        im = p.to_ndarray(format='rgb24')[::3, ::3].astype(int); ms = float(p.pts * p.time_base) * 1000; h, w, _ = im.shape
        o = (np.abs(im - np.array([255, 160, 0])).max(2) < 60); v = (np.abs(im - np.array([123, 79, 208])).max(2) < 40)
        cols, rows = np.nonzero(o.mean(0) > .2)[0], np.nonzero(o.mean(1) > .2)[0]
        if len(cols) < 4 or not v.any(): continue
        # Inner edges of the outline against the edges of B's violet bar: 0 when both moved together.
        left = cols[cols < w / 2].max() + 1 if (cols < w / 2).any() else 0; right = cols[cols > w / 2].min() - 1 if (cols > w / 2).any() else w - 1; top = rows[rows < h / 2].max() + 1 if (rows < h / 2).any() else 0
        vc, vr = np.nonzero(v.mean(0) > v.mean(0).max() * .5)[0], np.nonzero(v.mean(1) > v.mean(1).max() * .5)[0]; width = right - left + 1
        if last and abs(width - last[1]) > 0: gaps.append((max(abs(vc.min() - left), abs(vc.max() - right), abs(vr.min() - top)), ms - last[0]))
        last = (ms, width)
    g = np.array([x[0] for x in gaps]); s = np.array([x[1] for x in gaps])
    print(f'   while zooming: {len(g)} pictures, {np.median(s):.0f} ms apart (median), {s.max():.0f} at most; B against its outline: {np.median(g) * 3:.0f} px off (median), {np.percentile(g, 95) * 3:.0f} (95 of 100); {mem.strip()[:40]}')
    # Touches go to B, wherever its picture is.
    w, h = map(int, re.search(r'size: (\d+)x(\d+)', sh('wm size')).groups()); sh('logcat -c')
    if 'app.umobi.lab.a' in sh('dumpsys window | grep mCurrentFocus'): sh(f'CLASSPATH=/data/local/tmp/inject.jar app_process / app.umobi.lab.Inject d1,{int(w * .5)},{int(h * .5)} s40 u1')
    time.sleep(.3); print('   a tap on the box:', '; '.join(l.split(': ', 1)[1] for l in sh('logcat -d -s SWITCH').splitlines() if 'touched' in l) or 'nothing')
sh('am force-stop app.umobi.lab.a; am force-stop app.umobi.lab.b; rm /data/local/tmp/e.mp4')
