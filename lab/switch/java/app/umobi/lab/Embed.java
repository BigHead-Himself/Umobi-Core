package app.umobi.lab;

import android.animation.ValueAnimator;
import android.app.Activity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.graphics.Canvas;
import android.graphics.RectF;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Message;
import android.os.Messenger;
import android.view.SurfaceControlViewHost;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.Choreographer;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import java.util.ArrayList;
import java.util.Collections;

/** A's canvas with B's live page in the box: B draws and gets the touches, A only places and scales it. No app switch at all.
 *  am start -n app.umobi.lab.a/app.umobi.lab.Embed [--es how scale|layout] [--ei n 1..12] [--es order below|top] [--ei die ms after showing] [--es from <package that lends>] */
public class Embed extends Activity implements ServiceConnection {
  Messenger to; SurfaceView[] views; ImageView[] stills; Frame frame; int n, shown, die; boolean top; String how; float z;
  final Messenger back = new Messenger(new Handler(Looper.getMainLooper(), this::got));

  class Frame extends FrameLayout {                      // draws the box's outline, so that a recording shows if B's picture keeps up with it
    final android.graphics.Paint p = new android.graphics.Paint(); RectF r; Frame(Context c) { super(c); setWillNotDraw(false); }
    // Typing for a lent page: Android 12 gives a lent view no keyboard, so A takes the text and passes it on.
    @Override public boolean onCheckIsTextEditor() { return typing >= 0; }
    @Override public android.view.inputmethod.InputConnection onCreateInputConnection(android.view.inputmethod.EditorInfo e) {
      if (typing < 0) return null; e.inputType = android.text.InputType.TYPE_CLASS_TEXT | android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS; e.imeOptions = android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI; Scene.log("A", "the keyboard writes into A, for page " + typing + " at");
      return new android.view.inputmethod.BaseInputConnection(this, true) { int composing;
        @Override public boolean commitText(CharSequence s, int c) { type(s.toString(), composing); composing = 0; return true; } @Override public boolean setComposingText(CharSequence s, int c) { type(s.toString(), composing); composing = s.length(); return true; }
        @Override public boolean finishComposingText() { composing = 0; return true; } @Override public boolean deleteSurroundingText(int b, int a) { type("", b); return true; } };
    }
    @Override public boolean onKeyDown(int k, android.view.KeyEvent e) { int c = e.getUnicodeChar(); if (typing < 0 || c < 32 && k != android.view.KeyEvent.KEYCODE_DEL) return super.onKeyDown(k, e); if (c < 32) type("", 1); else type(new String(Character.toChars(c)), 0); return true; }
    @Override protected void dispatchDraw(Canvas c) { super.dispatchDraw(c); if (r != null) { p.setStyle(android.graphics.Paint.Style.STROKE); p.setStrokeWidth(12); p.setColor(0xffffa000); c.drawRect(r.left - 6, r.top - 6, r.right + 6, r.bottom + 6, p); } }
  }
  int typing = -1;
  void type(String s, int drop) { try { if (drop > 0) to.send(Message.obtain(null, 10, typing, drop)); if (!s.isEmpty()) { Message m = Message.obtain(null, 9, typing, 0); Bundle b = new Bundle(); b.putString("text", s); m.setData(b); to.send(m); } } catch (Exception e) {} }
  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); how = getIntent().getStringExtra("how"); if (how == null) how = "scale"; n = getIntent().getIntExtra("n", 1); die = getIntent().getIntExtra("die", 0); top = "top".equals(getIntent().getStringExtra("order"));
    getWindow().getAttributes().layoutInDisplayCutoutMode = 3; frame = new Frame(this); frame.setBackgroundColor(0xff14121a); setContentView(frame);
    getWindow().setDecorFitsSystemWindows(false); WindowInsetsController c = getWindow().getInsetsController(); c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE); c.hide(WindowInsets.Type.systemBars());
    Scene.log("A", "bind"); frame.post(() -> bindService(new Intent().setClassName(getIntent().hasExtra("from") ? getIntent().getStringExtra("from") : "app.umobi.lab.b", "app.umobi.lab.HostService"), this, BIND_AUTO_CREATE | BIND_IMPORTANT));
  }
  @Override public void onServiceConnected(ComponentName c, IBinder s) {
    Scene.log("A", "connected"); to = new Messenger(s); int w = frame.getWidth(), h = frame.getHeight();
    if (views != null) { shown = 0; for (int i = 0; i < n; i++) send(HostService.OPEN, i, views[i].getLayoutParams().width, views[i].getLayoutParams().height, views[i]); return; }   // B is back after it ended; the still pictures stay until its views are here
    views = new SurfaceView[n]; stills = new ImageView[n];
    for (int i = 0; i < n; i++) {
      ImageView q0 = stills[i] = new ImageView(this); q0.setScaleType(ImageView.ScaleType.FIT_XY); q0.setPivotX(0); q0.setPivotY(0); q0.setVisibility(View.GONE);
      SurfaceView v = views[i] = new SurfaceView(this); int id = i; v.setPivotX(0); v.setPivotY(0); v.setZOrderOnTop(top);
      // Above A's window, the system gives touches to B. Below it, A gets them first and passes on what isn't its own (a zoom, a modifier held).
      if (!top) v.setOnTouchListener((x, e) -> { Message m = Message.obtain(null, HostService.TOUCH, id, 0); Bundle b = new Bundle(); b.putParcelable("event", e); m.setData(b); try { to.send(m); } catch (Exception q) {} return true; });
      RectF r = rect(i, 0); boolean sc = how.equals("scale"); frame.addView(v, new FrameLayout.LayoutParams(sc ? w : Math.round(r.width()), sc ? h : Math.round(r.height()))); frame.addView(q0, new FrameLayout.LayoutParams(w, h)); place(i, 0);   // the still picture lies over the live one, and only shows while there is none
      v.getHolder().addCallback(new SurfaceHolder.Callback() {
        @Override public void surfaceCreated(SurfaceHolder x) { if (v.getTag() == null) { v.setTag(1); send(HostService.OPEN, id, v.getLayoutParams().width, v.getLayoutParams().height, v); } }
        @Override public void surfaceChanged(SurfaceHolder x, int f, int a, int b) {} @Override public void surfaceDestroyed(SurfaceHolder x) {}
      });
    }
  }
  RectF rect(int i, float z) {
    float w = frame.getWidth(), h = frame.getHeight(); if (n == 1) return Scene.box(z, w, h);
    int c = n <= 4 ? 2 : 3; float k = .9f / c, s = 1 + z; return new RectF(w * s * (.05f + i % c * k), h * s * (.05f + i / c * k), w * s * (.05f + i % c * k + k * .92f), h * s * (.05f + i / c * k + k * .92f));   // the whole canvas twice as large
  }
  void place(int i, float z) {
    RectF r = rect(i, z); SurfaceView v = views[i];
    if (how.equals("scale")) { v.setTranslationX(r.left); v.setTranslationY(r.top); v.setScaleX(r.width() / frame.getWidth()); v.setScaleY(r.height() / frame.getHeight()); }
    else { v.setTranslationX(Math.round(r.left)); v.setTranslationY(Math.round(r.top)); int w = Math.round(r.width()), h = Math.round(r.height()); if (v.getLayoutParams().width != w) { v.setLayoutParams(new FrameLayout.LayoutParams(w, h)); if (v.getTag() != null) send(HostService.SIZE, i, w, h, null); } }
    ImageView q = stills[i]; q.setTranslationX(r.left); q.setTranslationY(r.top); q.setScaleX(r.width() / frame.getWidth()); q.setScaleY(r.height() / frame.getHeight());
    if (i == 0) { frame.r = r; frame.invalidate(); }
  }
  void send(int what, int id, int w, int h, SurfaceView v) {
    Message m = Message.obtain(null, what, id, 0); Bundle b = new Bundle(); b.putInt("w", w); b.putInt("h", h); if (v != null) { b.putBinder("token", v.getHostToken()); b.putInt("display", getDisplay().getDisplayId()); } m.setData(b); m.replyTo = back;
    try { to.send(m); } catch (Exception e) { Scene.log("A", "send failed " + e + " at"); }
  }
  boolean got(Message m) {
    if (m.what == 8) { typing = m.arg1; frame.setFocusable(true); frame.setFocusableInTouchMode(true); frame.requestFocus(); getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(frame, 0); return true; }
    if (m.what == HostService.DRAWN) { int i = m.arg1; frame.postDelayed(() -> { stills[i].setVisibility(View.GONE); Scene.log("A", "live again " + i + " at"); }, 150); return true; }
    m.getData().setClassLoader(SurfaceControlViewHost.SurfacePackage.class.getClassLoader()); SurfaceControlViewHost.SurfacePackage p = m.getData().getParcelable("surface"); views[m.arg1].setChildSurfacePackage(p); views[m.arg1].setVisibility(View.VISIBLE); stills[m.arg1].setImageBitmap(m.getData().getParcelable("still")); Scene.log("A", "shows view " + m.arg1 + " at");
    if (++shown == n) { Scene.log("A", "shows all"); if (die > 0) { frame.postDelayed(() -> send(HostService.DIE, 0, 0, 0, null), die); die = 0; } else if (!done) { done = true; frame.postDelayed(this::zoom, 900); } } return true;
  }
  void zoom() { ValueAnimator a = ValueAnimator.ofFloat(0, 1, 1, 0); a.setDuration(2400); a.addUpdateListener(x -> { z = (float) x.getAnimatedValue(); for (int i = 0; i < n; i++) place(i, z); }); a.start(); Scene.log("A", "zoom");
    ArrayList<Float> gaps = new ArrayList<>(); long[] last = {0}; Choreographer.FrameCallback[] f = {null}; f[0] = t -> { if (last[0] != 0) gaps.add((t - last[0]) / 1e6f); last[0] = t; if (a.isRunning()) Choreographer.getInstance().postFrameCallback(f[0]); else {
      Collections.sort(gaps); int late = 0; for (float g : gaps) if (g > 25) late++; Scene.log("A", String.format(java.util.Locale.ROOT, "zoomed %d boxes: %d pictures, median %.1f ms, max %.1f ms, %d late, at", n, gaps.size(), gaps.get(gaps.size() / 2), gaps.get(gaps.size() - 1), late)); } }; Choreographer.getInstance().postFrameCallback(f[0]); }
  boolean done;
  @Override protected void onStop() { super.onStop(); Scene.log("A", "stopped"); if (views != null) send(HostService.SHOWN, 0, 0, 0, null); }
  @Override protected void onRestart() { super.onRestart(); if (views != null) send(HostService.SHOWN, 1, 0, 0, null); }
  @Override public void onServiceDisconnected(ComponentName c) { Scene.log("A", "B is gone"); for (int i = 0; i < n; i++) { stills[i].setVisibility(View.VISIBLE); views[i].setVisibility(View.INVISIBLE); } }   // Android 12 shows a second view in the same SurfaceView only after it moves, or when its surface is made anew, as here
}
