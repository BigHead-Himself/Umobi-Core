package app.umobi.lab;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.os.SystemClock;
import android.util.Log;
import android.view.MotionEvent;
import android.view.View;

/** A canvas with a box in it (z = 0), or the page inside that box over the whole screen (z = 1), and anything between.
 *  Both apps draw it the same, except for a square in the middle: red from A, blue from B. A thin green line
 *  crosses the screen once a second, at the same place in both, so a recording shows when each picture was drawn. */
public class Scene extends View {
  static void log(String who, String what) { Log.i("SWITCH", who + " " + what + " " + SystemClock.uptimeMillis()); }
  /** Pictures drawn in a second by this process, all its views together. */
  static int drawn; static long since;
  void count() { long t = SystemClock.uptimeMillis(); drawn++; if (since == 0) { since = t; drawn = 0; } if (t - since >= 1000) { log(who, "drew " + drawn * 1000 / (t - since) + " pictures a second at"); since = t; drawn = 0; } }
  final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG); final String who; float z; boolean first = true, onlyPage, paused; Runnable onFirst; int taps;
  Scene(Context c, String who, float z) { super(c); this.who = who; this.z = z; }
  /** The box, or the screen, or between. */
  static RectF box(float z, float w, float h) { return new RectF(lerp(w * .30f, 0, z), lerp(h * .30f, 0, z), lerp(w * .75f, w, z), lerp(h * .30f + h * .45f, h, z)); }
  static float lerp(float a, float b, float t) { return a + (b - a) * t; }

  @Override protected void onDraw(Canvas c) {
    float w = getWidth(), h = getHeight(); if (w == 0) return; if (c.isHardwareAccelerated()) count();
    if (!onlyPage) {
      c.drawColor(0xff14121a); p.setColor(0xff3a3349); RectF o = box(z, w, h); float k = o.width() / w;
      for (int i = 0; i < 3; i++) for (int j = 0; j < 4; j++) c.drawRoundRect(o.left + (i - 1) * w * .5f * k - w * .28f * k, o.top + (j - 1.5f) * h * .4f * k, o.left + (i - 1) * w * .5f * k, o.top + (j - 1.5f) * h * .4f * k + h * .2f * k, 20 * k, 20 * k, p);
      c.save(); c.translate(o.left, o.top); c.scale(k, k); page(c, w, h); c.restore();
    } else page(c, w, h);
    if (first && c.isHardwareAccelerated()) { first = false; log(who, "first picture"); if (onFirst != null) post(onFirst); }
    if (c.isHardwareAccelerated() && !paused) postInvalidateOnAnimation();
  }
  void page(Canvas c, float w, float h) {
    p.setColor(0xfff0ebe0); c.drawRect(0, 0, w, h, p); p.setColor(0xff7b4fd0); c.drawRect(0, 0, w, h * .1f, p);
    p.setColor(0xff9a94a8); for (int i = 0; i < 14; i++) if (i < 5 || i > 8) c.drawRect(w * .08f, h * (.16f + i * .055f), w * (i % 3 == 2 ? .6f : .9f), h * (.16f + i * .055f) + h * .015f, p);
    p.setColor(who.equals("A") ? 0xffe00000 : 0xff0000e0); c.drawRect(w * .4f, h * .46f, w * .6f, h * .56f, p);
    float x = SystemClock.uptimeMillis() % 1000 / 1000f * w; p.setColor(0xff00b050); c.drawRect(x - w * .008f, h * .93f, x + w * .008f, h * .985f, p);
    if (taps > 0) { p.setColor(0xffffffff); p.setTextSize(h * .05f); c.drawText(taps + " taps", w * .35f, h * .07f, p); }
  }
  @Override public boolean onTouchEvent(MotionEvent e) {
    if (e.getActionMasked() == MotionEvent.ACTION_DOWN) { taps++; log(who, "touched at " + Math.round(e.getX()) + "," + Math.round(e.getY()) + " after " + (SystemClock.uptimeMillis() - e.getEventTime()) + " ms, at"); }
    return true;
  }
}
