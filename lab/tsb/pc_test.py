"""python pc_test.py : the page in a headless browser, on the PC's own terms.
Right button = finger 1 stays on a button, left button = finger 2 (a mouse alone), then the
same gestures with fingers. DevTools can't lift one finger of several (touchEnd lifts them all),
so the fingers are pointer events made in the page; device_test.py uses the real touch path."""
import json, sys, time
from playwright.sync_api import sync_playwright
OUT = sys.argv[1] if len(sys.argv) > 1 else None
URL = 'http://127.0.0.1:8017/index.html'
bad = 0
def check(name, got, want):
    global bad
    ok = got == want; bad += not ok
    print('ok  ' if ok else 'BAD ', name, '' if ok else f'\n     got  {got}\n     want {want}')
with sync_playwright() as p:
    b = p.chromium.launch()
    # ---- the mouse
    c = b.new_context(viewport={'width': 900, 'height': 700}); g = c.new_page(); g.goto(URL)
    acts = lambda: [' '.join(x for x in (a['kind'], a.get('phase') or str(a.get('target')), '+'.join(a['mods'])) if x) for a in g.evaluate("log.splice(0).filter(a=>a.kind)")]
    mid = lambda s: (lambda r: (r['x'] + r['width'] / 2, r['y'] + r['height'] / 2))(g.locator(s).bounding_box())
    M = lambda m: mid(f'.m[data-mod={m}]'); T = lambda i: mid(f'.t[data-i="{i}"]')
    def click(at, button='left'): g.mouse.move(*at); g.mouse.down(button=button); g.mouse.up(button=button)
    click(M('Ctrl'), 'right'); check('finger 1 stays on Ctrl', g.evaluate("tsb.state('Ctrl')"), 'held')
    if OUT: g.screenshot(path=OUT + '/tsb-pc.png')
    click(T(7)); click(T(9)); click(M('Ctrl'), 'right'); click(T(3))
    check('right-click pins, left clicks tap', acts(), ['tap 7 Ctrl', 'tap 9 Ctrl', 'tap 3'])
    click(M('Shift')); click(T(5)); click(T(6)); check('left click arms for one tap', acts(), ['tap 5 Shift', 'tap 6'])
    click(M('Ctrl'), 'right'); click(M('Shift'), 'right'); click(T(8)); click(M('Shift'), 'right'); click(T(2)); click(M('Ctrl'), 'right')
    check('two fingers pinned', acts(), ['tap 8 Ctrl+Shift', 'tap 2 Ctrl'])
    check('nothing left on', g.evaluate("['Rm','Ctrl','Shift','Alt','Tab','Caps'].map(m=>tsb.state(m)).join(' ')"), 'off off off off off off')
    for e in ('left', 'right', 'top', 'bottom'):
        g.select_option('#edge', e); r = g.locator('#shelf').bounding_box(); a = g.locator('#area').bounding_box()
        side = {'left': r['x'] < a['x'], 'right': r['x'] > a['x'], 'top': r['y'] < a['y'], 'bottom': r['y'] > a['y']}[e]
        n = g.evaluate("[...document.querySelectorAll('.m')].filter(b=>{const r=b.getBoundingClientRect();return r.left>=0&&r.top>=0&&r.right<=innerWidth&&r.bottom<=innerHeight}).length")
        check(f'shelf at the {e}, all buttons on screen', (side, n), (True, 6))
    c.close()
    # ---- emulated fingers on a phone-sized page
    c = b.new_context(viewport={'width': 412, 'height': 892}, has_touch=True, is_mobile=True, device_scale_factor=2); g = c.new_page(); g.goto(URL)
    where = {}
    def send(kind, i):
        g.evaluate("""([kind,id,x,y])=>(document.elementFromPoint(x,y)||document.body).dispatchEvent(new PointerEvent(kind,
            {pointerId:id,pointerType:'touch',isPrimary:id===1,clientX:x,clientY:y,bubbles:true,cancelable:true,buttons:kind==='pointerup'?0:1}))""", [kind, i, *where[i]])
    def down(i, at): where[i] = at; send('pointerdown', i)
    def move(i, at): where[i] = at; send('pointermove', i)
    def up(i): send('pointerup', i); del where[i]
    down(1, M('Ctrl')); down(2, T(7)); up(2); down(2, T(9)); up(2); up(1); down(2, T(3)); up(2)
    check('hold and tap with two fingers', acts(), ['tap 7 Ctrl', 'tap 9 Ctrl', 'tap 3'])
    down(1, M('Ctrl')); down(2, T(7)); up(1); up(2); down(2, T(3)); up(2)
    check('modifier let go first', acts(), ['tap 7 Ctrl', 'tap 3'])
    down(1, M('Ctrl')); up(1); down(2, T(7)); up(2); down(2, T(3)); up(2)
    check('tap, then tap', acts(), ['tap 7 Ctrl', 'tap 3'])
    x, y = M('Shift'); down(1, (x, y)); move(1, (x, y - 60)); move(1, T(6)); up(1); check('slide', acts(), ['tap 6 Shift'])
    px, py = mid('#pad'); down(2, (px, py)); move(2, (px + 40, py + 5)); down(1, M('Shift')); move(2, (px + 60, py + 9)); up(1); up(2)
    check('a drag follows Shift live', acts(), ['drag start', 'drag move', 'drag mods Shift', 'drag move Shift', 'drag mods', 'drag end'])
    down(1, M('Tab')); down(2, T(6)); down(3, T(15)); a6, a15 = T(6), T(15)
    for k in range(1, 6): move(2, (a6[0], a6[1] + 12 * k)); move(3, (a15[0], a15[1] - 12 * k))
    if OUT: g.screenshot(path=OUT + '/tsb-pinch.png')
    z = g.evaluate("getComputedStyle(document.getElementById('area')).transform"); up(2); up(3); up(1)
    got = acts(); check('Tab + pinch zooms out', (got[0], got[-1], z != 'none' and float(z.split('(')[1].split(',')[0]) < .8), ('pinch start Tab', 'pinch end Tab', True))
    # ---- the trial records what it should
    g.select_option('#edge', 'left'); g.select_option('#how', 'hold'); g.click('#trial'); acts()
    for k in range(8):
        w = g.evaluate("(()=>{const e=document.querySelector('.goal');return {i:+e.dataset.i,mod:e.textContent}})()")
        if k == 3: down(2, T(w['i'] % 20 + 1)); up(2)                 # one wrong on purpose
        down(1, M(w['mod'])); time.sleep(.02); down(2, T(w['i'])); up(2); up(1)
    r = json.loads(g.evaluate("localStorage.getItem('tsb-trial')"))
    check('trial: 8 right taps, one wrong at first', (len(r), sum(1 for x in r if x['wrong']), {x['how'] for x in r}, {x['edge'] for x in r}), (8, 1, {'hold'}, {'left'}))
    if OUT: g.screenshot(path=OUT + '/tsb-results.png')
    b.close()
print('all right' if not bad else f'{bad} wrong'); sys.exit(bool(bad))
