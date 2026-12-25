package app.umobi.lab;

import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.MotionEvent;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.lang.reflect.Method;
import java.util.ArrayList;

/** Several fingers at once, through the system's own input path, as scrcpy does. Runs as the shell user:
 *    adb shell CLASSPATH=/data/local/tmp/inject.jar app_process / app.umobi.lab.Inject d1,100,900 s80 d2,400,300 s40 u2 u1
 *  Steps: d<finger>,x,y down   m<finger>,x,y[,ms] move, in steps over ms   u<finger> up   c cancel   s<ms> wait.
 *  Without steps it reads lines of steps and answers "done <uptime ms>" to each. */
public class Inject {
  static final class Finger { int id; float x, y; }
  static final ArrayList<Finger> fingers = new ArrayList<>();
  static Object manager; static Method inject; static long downTime;

  public static void main(String[] args) throws Exception {
    try { Class<?> c = Class.forName("android.hardware.input.InputManagerGlobal"); manager = c.getMethod("getInstance").invoke(null); }
    catch (ClassNotFoundException e) { Class<?> c = Class.forName("android.hardware.input.InputManager"); manager = c.getMethod("getInstance").invoke(null); }
    inject = manager.getClass().getMethod("injectInputEvent", InputEvent.class, int.class);
    if (args.length > 0) { run(args); return; }
    System.out.println("ready");
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
    for (String l; (l = in.readLine()) != null; ) { if (l.trim().isEmpty()) continue; run(l.trim().split("\\s+")); System.out.println("done " + SystemClock.uptimeMillis()); }
  }

  static void run(String[] steps) throws Exception {
    for (String s : steps) {
      char k = s.charAt(0); String[] a = s.substring(1).split(",");
      if (k == 's') { Thread.sleep(Long.parseLong(a[0])); continue; }
      if (k == 'c') { send(MotionEvent.ACTION_CANCEL, 0); fingers.clear(); continue; }
      int id = Integer.parseInt(a[0]), i = 0;
      while (i < fingers.size() && fingers.get(i).id != id) i++;
      if (k == 'd') {
        Finger f = new Finger(); f.id = id; f.x = Float.parseFloat(a[1]); f.y = Float.parseFloat(a[2]); fingers.add(f); i = fingers.size() - 1;
        if (i == 0) downTime = SystemClock.uptimeMillis();
        send(i == 0 ? MotionEvent.ACTION_DOWN : MotionEvent.ACTION_POINTER_DOWN, i);
      } else if (k == 'u') {
        send(fingers.size() == 1 ? MotionEvent.ACTION_UP : MotionEvent.ACTION_POINTER_UP, i); fingers.remove(i);
      } else if (k == 'm') {
        Finger f = fingers.get(i); float x0 = f.x, y0 = f.y, x1 = Float.parseFloat(a[1]), y1 = Float.parseFloat(a[2]);
        long ms = a.length > 3 ? Long.parseLong(a[3]) : 0, t0 = SystemClock.uptimeMillis();
        for (float q = ms == 0 ? 1 : 0; ; ) {
          if (ms > 0) { Thread.sleep(8); q = Math.min(1, (SystemClock.uptimeMillis() - t0) / (float) ms); }
          f.x = x0 + (x1 - x0) * q; f.y = y0 + (y1 - y0) * q; send(MotionEvent.ACTION_MOVE, i); if (q >= 1) break;
        }
      } else throw new IllegalArgumentException(s);
    }
  }

  static void send(int action, int index) throws Exception {
    int n = fingers.size(); MotionEvent.PointerProperties[] p = new MotionEvent.PointerProperties[n]; MotionEvent.PointerCoords[] c = new MotionEvent.PointerCoords[n];
    for (int i = 0; i < n; i++) {
      p[i] = new MotionEvent.PointerProperties(); p[i].id = fingers.get(i).id; p[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
      c[i] = new MotionEvent.PointerCoords(); c[i].x = fingers.get(i).x; c[i].y = fingers.get(i).y; c[i].pressure = 1; c[i].size = 1;
    }
    MotionEvent e = MotionEvent.obtain(downTime, SystemClock.uptimeMillis(), action | index << MotionEvent.ACTION_POINTER_INDEX_SHIFT, n, p, c, 0, 0, 1, 1, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
    if (!(boolean) inject.invoke(manager, e, 0)) System.err.println("refused: " + e);
  }
}
