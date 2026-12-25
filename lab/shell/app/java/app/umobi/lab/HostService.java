package app.umobi.lab;

import android.app.Service;
import android.content.Intent;
import android.hardware.display.DisplayManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Message;
import android.os.Messenger;
import android.view.Display;
import android.view.MotionEvent;
import android.view.SurfaceControlViewHost;
import java.util.HashMap;

/** Lends a page drawn by Rust to another app (Android 11+). The same messages as in lab/switch, so its "Embed" can show it: --es from app.umobi.lab.shell */
public class HostService extends Service {
  static final int OPEN = 1, SIZE = 2, CLOSE = 3, TOUCH = 4, DIE = 5, SHOWN = 6, DRAWN = 7, WANTS = 8, TEXT = 9, DELETE = 10;
  final HashMap<Integer, RustView> views = new HashMap<>(); final HashMap<Integer, SurfaceControlViewHost> open = new HashMap<>();
  final Handler h = new Handler(Looper.getMainLooper(), this::on);
  @Override public IBinder onBind(Intent i) { return new Messenger(h).getBinder(); }
  boolean on(Message m) {
    Bundle b = m.getData(); int id = m.arg1, w = b.getInt("w"), hh = b.getInt("h");
    try {
      if (m.what == OPEN) {
        Display d = getSystemService(DisplayManager.class).getDisplay(b.getInt("display")); SurfaceControlViewHost v = new SurfaceControlViewHost(createDisplayContext(d), d, b.getBinder("token"));
        RustView r = new RustView(createDisplayContext(d), "moving", ""); v.setView(r, w, hh); open.put(id, v); views.put(id, r); Messenger to = m.replyTo; r.wants = () -> { try { to.send(Message.obtain(null, WANTS, id, 0)); } catch (Exception e) {} };
        Message a = Message.obtain(null, OPEN, id, 0); Bundle rb = new Bundle(); rb.putParcelable("surface", v.getSurfacePackage()); a.setData(rb); m.replyTo.send(a); told(r, m.replyTo, id);
      } else if (m.what == SIZE && open.containsKey(id)) open.get(id).relayout(w, hh);
      else if (m.what == TOUCH && views.containsKey(id)) { b.setClassLoader(MotionEvent.class.getClassLoader()); MotionEvent e = b.getParcelable("event"); views.get(id).dispatchTouchEvent(e); e.recycle(); }
      else if (m.what == TEXT && views.containsKey(id)) views.get(id).put(b.getString("text"));
      else if (m.what == DELETE && views.containsKey(id)) views.get(id).drop(m.arg2);
      else if (m.what == SHOWN) for (RustView r : views.values()) RustView.paused(r.to, id == 0 ? 1 : 0);
      else if (m.what == DIE) android.os.Process.killProcess(android.os.Process.myPid());
      else if (m.what == CLOSE && open.containsKey(id)) { RustView.end(views.remove(id).to); open.remove(id).release(); }
    } catch (Exception e) { android.util.Log.e("UMOBI", "host", e); }
    return true;
  }
  /** Says when the first picture is there. */
  void told(RustView r, Messenger back, int id) {
    if (RustView.pictures(r.to) == 0) { h.postDelayed(() -> told(r, back, id), 16); return; }
    try { back.send(Message.obtain(null, DRAWN, id, 0)); } catch (Exception e) {}
  }
}
