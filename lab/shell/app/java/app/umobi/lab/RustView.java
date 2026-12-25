package app.umobi.lab;

import android.content.Context;
import android.os.Build;
import android.os.Process;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.nio.charset.StandardCharsets;

/** Everything Rust can't get from Android without Java: a surface, the fingers with their times, and the keyboard's text. */
public class RustView extends SurfaceView implements SurfaceHolder.Callback {
  static { System.loadLibrary("lab_shell"); }
  static native long start(byte[] page, byte[] backend, long processStarted);
  static native void surface(long to, Surface s, int w, int h, float scale);
  static native void gone(long to);
  static native void touch(long to, int action, int finger, float x, float y, long at);
  static native void text(long to, byte[] text);
  static native void delete(long to, int n);
  static native void paused(long to, int paused);
  static native int pictures(long to);
  static native void covered(long to, int bottom);
  static native void end(long to);

  final long to;
  Runnable wants;                                     // asks the app that shows this page for its keyboard, where Android doesn't give a lent view one
  final StringBuilder before = new StringBuilder();   // what stands before the cursor, for keyboards that ask
  int composing;

  public RustView(Context c, String page, String backend) {
    super(c); to = start(page.getBytes(StandardCharsets.UTF_8), backend.getBytes(StandardCharsets.UTF_8), Process.getStartUptimeMillis() * 1000000L);
    getHolder().addCallback(this); setFocusable(true); setFocusableInTouchMode(true);
    if (Build.VERSION.SDK_INT >= 30) setOnApplyWindowInsetsListener((v, i) -> { covered(to, i.getInsets(android.view.WindowInsets.Type.ime()).bottom); return i; });   // how much the keyboard covers
  }
  @Override public void surfaceCreated(SurfaceHolder h) {}
  @Override public void surfaceChanged(SurfaceHolder h, int f, int w, int hh) { surface(to, h.getSurface(), w, hh, getResources().getDisplayMetrics().density); }
  @Override public void surfaceDestroyed(SurfaceHolder h) { gone(to); }

  @Override public boolean onTouchEvent(MotionEvent e) {
    int a = e.getActionMasked(), i = e.getActionIndex(); long at = Build.VERSION.SDK_INT >= 34 ? e.getEventTimeNanos() : e.getEventTime() * 1000000L;
    if (a == MotionEvent.ACTION_DOWN) requestUnbufferedDispatch(e);                      // moves at once, not gathered for the next picture
    if (a == MotionEvent.ACTION_DOWN || a == MotionEvent.ACTION_POINTER_DOWN) touch(to, 0, e.getPointerId(i), e.getX(i), e.getY(i), at);
    else if (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_POINTER_UP) touch(to, 1, e.getPointerId(i), e.getX(i), e.getY(i), at);
    else for (int p = 0; p < e.getPointerCount(); p++) touch(to, a == MotionEvent.ACTION_MOVE ? 2 : 3, e.getPointerId(p), e.getX(p), e.getY(p), at);
    if (a == MotionEvent.ACTION_UP && e.getY() < 44 * getResources().getDisplayMetrics().density) {   // the text line of the test page
      boolean f = requestFocus(); boolean s = getContext().getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(this, 0); android.util.Log.i("UMOBI", "asks for the keyboard: focus " + f + ", window focus " + hasWindowFocus() + ", answer " + s); if (!s && wants != null) wants.run();
    }
    return true;
  }

  void put(CharSequence s) { before.append(s); text(to, s.toString().getBytes(StandardCharsets.UTF_8)); }
  void drop(int n) { n = Math.min(n, before.length()); int c = before.codePointCount(before.length() - n, before.length()); before.setLength(before.length() - n); if (c > 0) delete(to, c); }
  @Override public boolean onCheckIsTextEditor() { return true; }
  @Override public InputConnection onCreateInputConnection(EditorInfo e) {
    e.inputType = InputType.TYPE_CLASS_TEXT; e.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_ACTION_NONE; composing = 0;
    android.util.Log.i("UMOBI", "the keyboard writes into this view");
    return new BaseInputConnection(this, true) {
      @Override public boolean commitText(CharSequence s, int cursor) { drop(composing); composing = 0; put(s); return true; }
      @Override public boolean setComposingText(CharSequence s, int cursor) { drop(composing); put(s); composing = s.length(); return true; }
      @Override public boolean finishComposingText() { composing = 0; return true; }
      @Override public boolean deleteSurroundingText(int b, int a) { drop(b); return true; }
      @Override public CharSequence getTextBeforeCursor(int n, int f) { return before.substring(Math.max(0, before.length() - n)); }
      @Override public CharSequence getTextAfterCursor(int n, int f) { return ""; }
      @Override public CharSequence getSelectedText(int f) { return null; }
    };
  }
  @Override public boolean onKeyDown(int k, KeyEvent e) {
    if (k == KeyEvent.KEYCODE_DEL) { drop(1); return true; }
    int c = e.getUnicodeChar(); if (c >= 32) { put(new String(Character.toChars(c))); return true; } return super.onKeyDown(k, e);
  }
}
