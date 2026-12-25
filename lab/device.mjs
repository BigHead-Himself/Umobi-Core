// Drives a test app on a device: starts it, reads its WebView, and puts fingers on the screen (lab/inject).
import { spawn, execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
// ANDROID_HOME, or tools/local.env (NAME=value lines, not in git).
const local = () => { try { return readFileSync(new URL('../tools/local.env', import.meta.url), 'utf8').match(/^ANDROID_HOME=(.*)$/m)[1].trim(); } catch { throw new Error('Set ANDROID_HOME, or write it into tools/local.env'); } };
const SDK = process.env.ANDROID_HOME || local();
export const ADB = SDK + '/platform-tools/adb' + (process.platform === 'win32' ? '.exe' : '');
export const sleep = ms => new Promise(r => setTimeout(r, ms));
export class Device {
  constructor(serial, port) { this.serial = serial; this.port = port; }
  adb(...a) { return execFileSync(ADB, ['-s', this.serial, ...a], { encoding: 'utf8', maxBuffer: 1 << 28 }).replace(/\r/g, ''); }
  sh(c) { return this.adb('shell', c); }
  shot(file) { const d = execFileSync(ADB, ['-s', this.serial, 'exec-out', 'screencap', '-p'], { maxBuffer: 1 << 28 }); return import('node:fs').then(f => f.writeFileSync(file, d)); }
  focus() { return (this.sh('dumpsys window | grep mCurrentFocus | tail -1').match(/ (\S+)}/) || [])[1]; }
  // Fingers are only sent while `app` has the focus: this may be somebody's phone.
  async fingers(app) {
    this.app = app;
    this.inj = spawn(ADB, ['-s', this.serial, 'shell', 'CLASSPATH=/data/local/tmp/inject.jar app_process / app.umobi.lab.Inject']);
    this.wait = []; let buf = '';
    this.inj.stdout.on('data', d => { buf += d; for (let i; (i = buf.indexOf('\n')) >= 0; buf = buf.slice(i + 1)) this.wait.shift()?.(buf.slice(0, i).trim()); });
    this.inj.stderr.on('data', d => console.error('inject:', String(d).trim()));
    await new Promise(r => this.wait.push(r));
  }
  async put(steps) {
    if (!this.focus()?.startsWith(this.app)) throw new Error(`${this.focus()} has the focus, not ${this.app}: stopped`);
    const p = new Promise(r => this.wait.push(r)); this.inj.stdin.write(steps + '\n'); return p;
  }
  async web(pkg) {                       // the page inside the app, over the WebView's debugging socket
    for (let k = 0; k < 40; k++) {
      const pid = this.sh(`pidof ${pkg} || true`).trim();
      if (pid) try {
        this.adb('forward', `tcp:${this.port}`, `localabstract:webview_devtools_remote_${pid}`);
        const l = await (await fetch(`http://127.0.0.1:${this.port}/json`)).json(); const t = l.find(x => x.type === 'page' && !x.url.startsWith('about:'));
        if (t) { this.ws = new WebSocket(t.webSocketDebuggerUrl.replace(/ws:\/\/[^/]*/, `ws://127.0.0.1:${this.port}`)); break; }
      } catch {}
      await sleep(250);
    }
    if (!this.ws) throw new Error('no page');
    await new Promise((r, j) => { this.ws.onopen = r; this.ws.onerror = j; }); this.n = 0; this.asked = new Map();
    this.ws.onmessage = m => { const d = JSON.parse(m.data); const a = this.asked.get(d.id); if (a) { this.asked.delete(d.id); a(d); } };
  }
  async js(expression) {
    const id = ++this.n; const r = await new Promise(ok => { this.asked.set(id, ok); this.ws.send(JSON.stringify({ id, method: 'Runtime.evaluate', params: { expression, returnByValue: true, awaitPromise: true } })); });
    if (r.error || r.result.exceptionDetails) throw new Error(JSON.stringify(r.error || r.result.exceptionDetails.exception?.description || r.result.exceptionDetails.text)); return r.result.result.value;
  }
  close() { this.ws?.close(); this.inj?.stdin.end(); try { this.adb('forward', '--remove', `tcp:${this.port}`); } catch {} }
}
