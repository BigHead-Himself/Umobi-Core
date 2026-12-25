package app.umobi.lab;

import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.os.IBinder;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.WindowManager.LayoutParams;

/** A button at the screen's edge and a menu where the finger is, over any app ("display over other apps"). The app below keeps the focus and its keyboard. */
public class Overlay extends Service {
  @Override public IBinder onBind(Intent i) { return null; }
  @Override public int onStartCommand(Intent i, int f, int id) { if (button == null) { button = button(this, LayoutParams.TYPE_APPLICATION_OVERLAY); Match.log("button is over other apps"); } return START_NOT_STICKY; }
  View button;
  @Override public void onDestroy() { super.onDestroy(); if (button != null) getSystemService(WindowManager.class).removeView(button); button = null; View v = kept.remove(this); if (v != null) getSystemService(WindowManager.class).removeView(v); }

  static View button(Context x, int type) {
    WindowManager m = x.getSystemService(WindowManager.class); float d = x.getResources().getDisplayMetrics().density;
    View b = new View(x) {
      final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
      @Override protected void onDraw(Canvas c) { p.setColor(type == LayoutParams.TYPE_APPLICATION_OVERLAY ? 0xff8a63ff : 0xff40d6b2); c.drawRoundRect(0, 0, getWidth(), getHeight(), 14 * d, 14 * d, p); }
      @Override public boolean onTouchEvent(MotionEvent e) { if (e.getActionMasked() == MotionEvent.ACTION_DOWN) menu(x, type, e.getRawX() - 120 * d, e.getRawY(), e.getEventTime()); return true; }
    };
    LayoutParams l = new LayoutParams((int) (28 * d), (int) (90 * d), type, LayoutParams.FLAG_NOT_FOCUSABLE, PixelFormat.TRANSLUCENT); l.gravity = Gravity.RIGHT | Gravity.TOP; l.y = (int) ((type == LayoutParams.TYPE_APPLICATION_OVERLAY ? 260 : 380) * d); m.addView(b, l); return b;
  }
  /** The first menu makes a window; the next ones use the same window again, which is much quicker. */
  static final java.util.HashMap<Context, View> kept = new java.util.HashMap<>();
  static void menu(Context x, int type, float px, float py, long touched) {
    WindowManager m = x.getSystemService(WindowManager.class); View old = kept.get(x);
    if (old != null) {
      LayoutParams l = (LayoutParams) old.getLayoutParams(); Menu menu = (Menu) old.getTag(); android.util.DisplayMetrics s = x.getResources().getDisplayMetrics(); menu.place(px, py, s.widthPixels, s.heightPixels); l.x = (int) menu.at.left; l.y = (int) menu.at.top; menu.at.offset(-l.x, -l.y);
      l.alpha = 1; l.flags &= ~LayoutParams.FLAG_NOT_TOUCHABLE; m.updateViewLayout(old, l); old.invalidate(); old.getViewTreeObserver().registerFrameCommitCallback(() -> Match.log("menu over apps, window kept, on the screen " + (SystemClock.uptimeMillis() - touched) + " ms after the touch")); return;
    } float d = x.getResources().getDisplayMetrics().density; Menu menu = new Menu(d); android.util.DisplayMetrics s = x.getResources().getDisplayMetrics(); menu.place(px, py, s.widthPixels, s.heightPixels);
    int left = (int) menu.at.left, top = (int) menu.at.top; menu.at.offset(-left, -top);
    View v = new View(x) {
      @Override protected void onDraw(Canvas c) { menu.draw(c); }
      @Override public boolean onTouchEvent(MotionEvent e) { if (e.getActionMasked() == MotionEvent.ACTION_DOWN) { Match.log("menu over apps: " + Menu.ITEMS[Math.max(0, menu.item(e.getX(), e.getY()))]); if (x instanceof Helper) ((Helper) x).insert(Menu.ITEMS[Math.max(0, menu.item(e.getX(), e.getY()))]); } else if (e.getActionMasked() != MotionEvent.ACTION_OUTSIDE) return true; else if (((LayoutParams) getLayoutParams()).alpha == 0) return true; else Match.log("touched beside the menu"); LayoutParams l = (LayoutParams) getLayoutParams(); l.alpha = 0; l.flags |= LayoutParams.FLAG_NOT_TOUCHABLE; m.updateViewLayout(this, l); return true; }
    };
    LayoutParams l = new LayoutParams((int) menu.at.width(), (int) menu.at.height(), type, LayoutParams.FLAG_NOT_FOCUSABLE | LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH | LayoutParams.FLAG_LAYOUT_NO_LIMITS, PixelFormat.TRANSLUCENT); l.gravity = Gravity.LEFT | Gravity.TOP; l.x = left; l.y = top; l.windowAnimations = 0; v.setTag(menu); kept.put(x, v); m.addView(v, l);
    v.getViewTreeObserver().registerFrameCommitCallback(() -> Match.log("menu over apps, new window, on the screen " + (SystemClock.uptimeMillis() - touched) + " ms after the touch"));
  }
}
