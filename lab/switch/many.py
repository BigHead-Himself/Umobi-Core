"""python lab/switch/many.py <serial> [1,4,9] [folder] : several boxes with B's live pages, B ending by itself, A covered by another app."""
import os, re, subprocess, sys, tempfile, time
import av, numpy as np
import pathlib; sys.path.insert(0, str(pathlib.Path(__file__).parents[2] / 'tools')); from adb import ADB
serial = sys.argv[1]; ns = [int(x) for x in (sys.argv[2] if len(sys.argv) > 2 else '1,4,9').split(',')]; d = sys.argv[3] if len(sys.argv) > 3 else tempfile.gettempdir()
def sh(c): return subprocess.run([ADB, '-s', serial, 'shell', c], capture_output=True, text=True).stdout.replace('\r', '')
def stop(): sh('am force-stop app.umobi.lab.a; am force-stop app.umobi.lab.b')
def start(extra): stop(); sh(f'logcat -c; am start -W -n app.umobi.lab.a/app.umobi.lab.Embed {extra}')
def log():
    m = [re.search(r'SWITCH\s*: (.*) (\d+)$', l) for l in sh('logcat -d -s SWITCH').splitlines()]; return [(x[1], int(x[2])) for x in m if x]
def pss(p): m = re.search(r'TOTAL PSS:\s+(\d+)', sh(f'dumpsys meminfo {p}')); return int(m[1]) // 1024 if m else 0
for n in [x for x in ns if x]:
    start(f'--ei n {n}'); time.sleep(5.2); l = log(); t0 = dict(reversed(l))['A bind']; a, b = pss('app.umobi.lab.a'), pss('app.umobi.lab.b')
    print(f"{serial[:4]} {n} boxes: all lent {dict(reversed(l)).get('A shows all', 0) - t0} ms after asking; " + '; '.join(k for k, _ in l if 'zoomed' in k or 'drew' in k)); print(f'   memory: A {a} MB, B {b} MB')
start('--ei n 1 --ei die 1500'); f = f'{d}/die-{serial[:4]}.mp4'; sh('screenrecord --bit-rate 16000000 --time-limit 5 /data/local/tmp/e.mp4'); l = log(); subprocess.run([ADB, '-s', serial, 'pull', '/data/local/tmp/e.mp4', f], capture_output=True)
i = [k for k, _ in l].index('B ends itself'); t = l[i][1]; print(f'{serial[:4]} B ends by itself: ' + ', '.join(f'{k} +{v - t}' for k, v in l[i:] if 'drew' not in k))
fr = []   # (time, size of the violet bar of B's page): live or as a still picture it is as large as at the start, until A zooms
for p in av.open(f).decode(video=0):
    im = p.to_ndarray(format='rgb24')[::4, ::4].astype(int); fr.append((float(p.pts * p.time_base) * 1000, int((np.abs(im - np.array([123, 79, 208])).max(2) < 40).sum())))
base = next(v for _, v in fr if v > 100); end = next((i for i, (_, v) in enumerate(fr) if v > base * 1.3), len(fr) - 1)
hole = [fr[i + 1][0] - fr[i][0] for i in range(end) if fr[i][1] < base * .7 and fr[i][0] > next(m for m, v in fr if v > 100)]   # a recorded picture stays until the next one
print(f"   recorded until the zoom: {end} pictures over {fr[end][0] - fr[0][0]:.0f} ms; time without B's page or its still picture: {sum(hole):.0f} ms")
start('--ei n 1'); time.sleep(1.5); sh('monkey -p app.umobi.lab.tsb -c android.intent.category.LAUNCHER 1'); time.sleep(3.2); l = log(); pid = sh('pidof app.umobi.lab.b').strip(); print(f'{serial[:4]} A covered by {re.search(r"mCurrentFocus=.*? (app[^/ ]*)", sh("dumpsys window | grep mCurrentFocus") + " mCurrentFocus=? app?")[1]}: B oom_score_adj {sh(f"cat /proc/{pid}/oom_score_adj").strip()}, A {sh("cat /proc/$(pidof app.umobi.lab.a)/oom_score_adj").strip()}; B drew until ' + str(max([v for k, v in l if k.startswith("B drew")]) - dict(l)["A stopped"]) + ' ms after A had stopped')
sh('am force-stop app.umobi.lab.tsb; rm /data/local/tmp/e.mp4'); stop()
