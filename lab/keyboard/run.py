"""lab/keyboard/run.py <serial> [step ...]: types on the lab's keyboard and says what arrived. Steps: field page secret menu hotkeys rust overlay helper. Needs target/keyboard.apk (and shell.apk for "rust").
It makes the lab's keyboard the device's keyboard and puts the old one back at the end: not for a phone somebody is using."""
import re, subprocess, sys, time, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parents[2] / 'tools'))
from adb import ADB
sys.stdout.reconfigure(encoding='utf-8')
serial, steps = sys.argv[1], sys.argv[2:] or ['field', 'page', 'secret', 'hotkeys', 'menu', 'rust', 'overlay', 'helper']
def sh(c): return subprocess.run([ADB, '-s', serial, 'shell', c], capture_output=True, text=True, encoding='utf-8').stdout
def log(clear=False):
    out = subprocess.run([ADB, '-s', serial, 'logcat', '-d', '-s', 'UMOBI:I', 'AndroidRuntime:E'], capture_output=True, text=True, encoding='utf-8').stdout
    return [re.sub(r'^.*?(UMOBI|AndroidRuntime) *: ', '', l) for l in out.splitlines() if 'UMOBI' in l or 'AndroidRuntime' in l]
w, h = map(int, re.search(r'(\d+)x(\d+)', sh('wm size')).groups()); d = int(re.search(r'(\d+)', sh('wm density').split(':')[-1]).group(1)) / 160
top = 0; key = 46 * d   # where the keys start: the keyboard says it
ROWS, STRIP = ['qwertyuiop', 'asdfghjkl<', 'zxcvbnm,.\n', ' '], ['Ctrl', 'Alt', 'Shift', 'Tab', 'Menu', 'Hide']
def at(k):
    if k in STRIP: return (w / 6 * (STRIP.index(k) + .5), top + key / 2)
    r = next(i for i, q in enumerate(ROWS) if k in q); return (w / 2 if r == 3 else w / 10 * (ROWS[r].index(k) + .5), top + key * (r + 1.5))
def keys(*ks, wait=.12): sh('; '.join(f'input tap {at(k)[0]:.0f} {at(k)[1]:.0f}; sleep {wait}' for k in ks))
def until(what, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        for x in log():
            if m := re.search(r'they start at ([\d.]+)', x): global top; top = float(m[1])
            if what in x: return True
        time.sleep(.3)
    print('   never came:', what); return False
def fields(extra, tap=None, mine=True):
    sh('am start -W -f 0x10008000 -n app.umobi.lab.keyboard/app.umobi.lab.Fields ' + extra)   # not -S: stopping the app would take its keyboard away; until("window focus true"); time.sleep(1); sh('logcat -c')
    if tap: sh(f'input tap {w * .4:.0f} {tap * d:.0f}'); (until('keys drawn') if mine else time.sleep(2)); time.sleep(.8)
def show(name, want=None):
    time.sleep(1); l = log(); print(f'== {name}'); [print('  ', x[:190]) for x in l if not x.startswith('key ') or 'replaced' in x]
    t = [x for x in l if x.startswith('key ')]
    ms = [(float(m[1]), float(m[2]), int(m[3])) for x in t if (m := re.search(r'matched in ([\d.]+) ms, handed over in ([\d.]+) ms, (\d+) ms after', x))]
    if ms: print('   %d keys: matched %.3f ms, handed over %.2f ms, %d ms after the touch (medians)' % (len(ms), *[sorted(c)[len(ms) // 2] for c in zip(*ms)]))
    sh('logcat -c')
old = sh('settings get secure default_input_method').strip(); me = 'app.umobi.lab.keyboard/app.umobi.lab.Umokey'
if old == me: old = 'com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME'
sh(f'ime enable {me}; ime set {me}; logcat -c')
try:
    if 'field' in steps: fields('--es focus field', 68); keys(*'hi btw umd, ckm.'); show('stock text field')
    if 'hotkeys' in steps: fields('--es focus field', 68); keys(*'abc', 'Ctrl', 'a', 'Ctrl', 'c', 'Ctrl', 'v', 'Ctrl', 'v', 'Ctrl', 'z', wait=.4); show('Ctrl+A, C, V, V, Z in the stock text field')
    if 'secret' in steps: fields('--es focus secret', 112); keys(*'btw btw.'); show('password field: nothing is replaced')
    if 'page' in steps: fields('--es focus page', 180); keys(*'hi btw umd. '); keys('Ctrl', 'a', 'Ctrl', 'c', 'Ctrl', 'v', 'Ctrl', 'v', wait=.4); show('text area in a web page')
    if 'menu' in steps:
        fields('--es focus field', 68); keys('a', 'Menu'); time.sleep(1); sh('screencap -p /data/local/tmp/menu.png'); sh(f'input tap {w / 2:.0f} {h * .3:.0f}'); time.sleep(.6); keys('b'); show('menu above the app, from the keyboard, without a permission')
    if 'rust' in steps: sh('am start -S -W -n app.umobi.lab.shell/app.umobi.lab.Page --es page phone --ez keyboard true'); until('keys drawn', 25); time.sleep(1); keys(*'hi btw umd. '); show('field drawn by Rust'); sh('am force-stop app.umobi.lab.shell')
    side, item = w - 10 * d, w - 130 * d - 60 * d   # the button at the right edge, and a line of the menu it opens
    if 'overlay' in steps:
        sh('appops set app.umobi.lab.keyboard SYSTEM_ALERT_WINDOW allow'); fields('--es focus field --ez overlay true', 68); keys('a')
        sh(f'input tap {side:.0f} {350 * d:.0f}'); time.sleep(.8); sh('screencap -p /data/local/tmp/overlay.png'); sh(f'input tap {item:.0f} {375 * d:.0f}'); time.sleep(.5); keys('b')
        sh(f'input tap {side:.0f} {350 * d:.0f}'); time.sleep(.5); keys('c'); show('button and menu over other apps, with the permission: the field below keeps its keyboard')
        sh('am start -W -n app.umobi.lab.shell/app.umobi.lab.Page'); time.sleep(3); sh('logcat -c'); sh(f'input tap {side:.0f} {350 * d:.0f}'); time.sleep(1); sh('screencap -p /data/local/tmp/overlay2.png'); sh(f'input tap {item:.0f} {375 * d:.0f}'); show('the same with another app in front')
        print('   priority of the process:', re.findall(r'cur=(-?\d+)', sh('dumpsys activity processes app.umobi.lab.keyboard | grep "oom:"')) or sh('cat /proc/$(pidof app.umobi.lab.keyboard)/oom_score_adj').strip())
        sh('am start -W -a android.settings.SETTINGS'); time.sleep(2); sh('screencap -p /data/local/tmp/overlay3.png'); sh('am force-stop com.android.settings; am force-stop app.umobi.lab.shell; am stopservice -n app.umobi.lab.keyboard/app.umobi.lab.Overlay; logcat -c')
    if 'helper' in steps:
        sh(f'ime set {old}'); sh('settings put secure enabled_accessibility_services app.umobi.lab.keyboard/app.umobi.lab.Helper; settings put secure accessibility_enabled 1'); time.sleep(2); fields('--es focus field', 68, mine=False)
        sh('input text "so%sbtw%s"'); time.sleep(1); sh('input text "umd."'); time.sleep(1); sh(f'input tap {side:.0f} {470 * d:.0f}'); time.sleep(1); sh('screencap -p /data/local/tmp/helper.png'); sh(f'input tap {item:.0f} {495 * d:.0f}'); show('hotstrings and a menu with the user\'s own keyboard, through the accessibility service')
        fields('--es focus page', 180, mine=False); time.sleep(2); sh('input text "so%sbtw%s"'); time.sleep(1.5); show('the same in a web page'); fields('--es focus secret', 112, mine=False); sh('input text "btw."'); time.sleep(1); show('the same in a password field')
        sh('am start -S -W -n app.umobi.lab.shell/app.umobi.lab.Page --es page phone --ez keyboard true'); time.sleep(4); sh('input text "so%sbtw%s"'); time.sleep(1); show('the same in the field drawn by Rust'); sh('am force-stop app.umobi.lab.shell')
        sh('settings delete secure enabled_accessibility_services; settings put secure accessibility_enabled 0')
finally:
    sh(f'ime set {old}'); print('keyboard is', sh('settings get secure default_input_method').strip())
