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
import android.view.SurfaceControlViewHost;
import java.util.HashMap;

/** Lends this app's page to another app: a live view, drawn by this process, that the other app shows inside its window (Android 11+). */
public class HostService extends Service {
  static final int OPEN = 1, SIZE = 2, CLOSE = 3, TOUCH = 4, DIE = 5, SHOWN = 6, DRAWN = 7; final HashMap<Integer, Scene> views = new HashMap<>(); final HashMap<Integer, SurfaceControlViewHost> open = new HashMap<>();
  final Handler h = new Handler(Looper.getMainLooper(), this::on);
  @Override public IBinder onBind(Intent i) { Scene.log("B", "bound"); return new Messenger(h).getBinder(); }
  boolean on(Message m) {
    Bundle b = m.getData(); int id = m.arg1, w = b.getInt("w"), hh = b.getInt("h");
    try {
      if (m.what == OPEN) {
        Display d = getSystemService(DisplayManager.class).getDisplay(b.getInt("display"));
        SurfaceControlViewHost v = new SurfaceControlViewHost(createDisplayContext(d), d, b.getBinder("token"));
        Scene s = new Scene(this, "B", 1); s.onlyPage = true; Messenger back = m.replyTo; s.onFirst = () -> { try { back.send(Message.obtain(null, DRAWN, id, 0)); } catch (Exception e) {} }; v.setView(s, w, hh); open.put(id, v); views.put(id, s);
        Message r = Message.obtain(null, OPEN, id, 0); Bundle rb = new Bundle(); rb.putParcelable("surface", v.getSurfacePackage());
        // A picture for the time without this app: while it starts, and after it has ended.
        android.graphics.Bitmap still = android.graphics.Bitmap.createBitmap(w / 2, hh / 2, android.graphics.Bitmap.Config.ARGB_8888); android.graphics.Canvas c = new android.graphics.Canvas(still); c.scale(.5f, .5f); s.page(c, w, hh); rb.putParcelable("still", still); r.setData(rb); m.replyTo.send(r); Scene.log("B", "lent " + w + "x" + hh + " at");
      } else if (m.what == SIZE && open.containsKey(id)) open.get(id).relayout(w, hh);
      else if (m.what == TOUCH && views.containsKey(id)) { b.setClassLoader(android.view.MotionEvent.class.getClassLoader()); android.view.MotionEvent e = b.getParcelable("event"); views.get(id).dispatchTouchEvent(e); e.recycle(); }
      // Nothing tells an embedded view that the app around it went out of sight: the host has to say it, or this process goes on drawing for nobody.
      else if (m.what == SHOWN) for (Scene s : views.values()) { s.paused = id == 0; s.invalidate(); }
      else if (m.what == DIE) { Scene.log("B", "ends itself"); android.os.Process.killProcess(android.os.Process.myPid()); }
      else if (m.what == CLOSE && open.containsKey(id)) open.remove(id).release();
    } catch (Exception e) { android.util.Log.e("SWITCH", "B host", e); }
    return true;
  }
}
