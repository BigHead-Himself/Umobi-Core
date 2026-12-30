package app.umobi;

import android.content.Context;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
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

/** Everything Rust can't get from Android without Java: a surface, the fingers with their times, and the text of keyboards. */
public class RustView extends SurfaceView implements SurfaceHolder.Callback {
  static { System.loadLibrary("umobi"); }
  static native void start(byte[] folder, byte[] own, byte[] how);
  static native void surface(Surface s, int w, int h, float scale);
  static native void gone();
  static native void touch(int action, int finger, float x, float y, long at);
  static native void told(byte[] what, byte[] with);

  /** Whoever does what Rust asks for: the page that is open. */
  interface Does { void does(String what, byte[] with); byte[] clip(); }
  static Does page;
  static final Handler main = new Handler(Looper.getMainLooper());

  static byte[] bytes(String s) { return s.getBytes(StandardCharsets.UTF_8); }
  static void tell(String what, String with) { told(bytes(what), bytes(with)); }

  /** Called from Rust's threads: a word, a line feed, and what goes with it. */
  static void want(byte[] all) {
    int n = 0; while (n < all.length && all[n] != '\n') n++;
    String what = new String(all, 0, n, StandardCharsets.UTF_8); byte[] with = java.util.Arrays.copyOfRange(all, Math.min(n + 1, all.length), all.length);
    main.post(() -> { if (page != null) page.does(what, with); });
  }
  /** Called from Rust's threads: the text in the clipboard, or null. */
  static byte[] clip() { Does p = page; return p == null ? null : p.clip(); }

  int composing;                                      // how many letters of the word that the keyboard is still at
  final StringBuilder before = new StringBuilder();   // what it has written so far, for keyboards that ask
  boolean writes;                                     // the phone's own keyboard is wanted

  public RustView(Context c) {
    super(c); getHolder().addCallback(this); setFocusable(true); setFocusableInTouchMode(true);
  }
  @Override public void surfaceCreated(SurfaceHolder h) {}
  @Override public void surfaceChanged(SurfaceHolder h, int f, int w, int hh) { surface(h.getSurface(), w, hh, getResources().getDisplayMetrics().density); }
  @Override public void surfaceDestroyed(SurfaceHolder h) { gone(); }

  @Override public boolean onTouchEvent(MotionEvent e) {
    int a = e.getActionMasked(), i = e.getActionIndex(); long at = Build.VERSION.SDK_INT >= 34 ? e.getEventTimeNanos() : e.getEventTime() * 1000000L;
    if (a == MotionEvent.ACTION_DOWN) requestUnbufferedDispatch(e);    // moves at once, not gathered for the next picture
    if (a == MotionEvent.ACTION_DOWN || a == MotionEvent.ACTION_POINTER_DOWN) touch(0, e.getPointerId(i), e.getX(i), e.getY(i), at);
    else if (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_POINTER_UP) touch(1, e.getPointerId(i), e.getX(i), e.getY(i), at);
    else for (int p = 0; p < e.getPointerCount(); p++) touch(a == MotionEvent.ACTION_MOVE ? 2 : 3, e.getPointerId(p), e.getX(p), e.getY(p), at);
    return true;
  }

  void put(CharSequence s) { before.append(s); tell("text", s.toString()); }
  void drop(int n) {
    n = Math.min(n, before.length()); int c = before.codePointCount(before.length() - n, before.length()); before.setLength(before.length() - n);
    for (int i = 0; i < c; i++) press("Backspace");
  }
  static void press(String key) { tell("key", key + " down"); tell("key", key + " up"); }

  @Override public boolean onCheckIsTextEditor() { return writes; }
  @Override public InputConnection onCreateInputConnection(EditorInfo e) {
    if (!writes) return null;
    e.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES; e.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI; composing = 0; before.setLength(0);
    return new BaseInputConnection(this, true) {
      @Override public boolean commitText(CharSequence s, int cursor) { drop(composing); composing = 0; if (s.toString().equals("\n")) press("Enter"); else put(s); return true; }
      @Override public boolean setComposingText(CharSequence s, int cursor) {
        // Only what is different is written again.
        String old = before.substring(before.length() - Math.min(composing, before.length())), now = s.toString(); int same = 0;
        while (same < old.length() && same < now.length() && old.charAt(same) == now.charAt(same)) same++;
        drop(old.length() - same); if (same < now.length()) put(now.substring(same)); composing = now.length(); return true;
      }
      @Override public boolean finishComposingText() { composing = 0; return true; }
      @Override public boolean deleteSurroundingText(int b, int a) { if (before.length() == 0) for (int i = 0; i < b; i++) press("Backspace"); else drop(b); return true; }
      @Override public boolean performEditorAction(int a) { press("Enter"); return true; }
      @Override public CharSequence getTextBeforeCursor(int n, int f) { return before.substring(Math.max(0, before.length() - n)); }
      @Override public CharSequence getTextAfterCursor(int n, int f) { return ""; }
      @Override public CharSequence getSelectedText(int f) { return null; }
    };
  }

  /** The keys of a keyboard that is plugged in, by the names that Rust knows. */
  static String name(int k) {
    switch (k) {
      case KeyEvent.KEYCODE_ENTER: case KeyEvent.KEYCODE_NUMPAD_ENTER: return "Enter";
      case KeyEvent.KEYCODE_DEL: return "Backspace";
      case KeyEvent.KEYCODE_FORWARD_DEL: return "Delete";
      case KeyEvent.KEYCODE_ESCAPE: return "Escape";
      case KeyEvent.KEYCODE_TAB: return "Tab";
      case KeyEvent.KEYCODE_SPACE: return "Space";
      case KeyEvent.KEYCODE_DPAD_UP: return "ArrowUp";
      case KeyEvent.KEYCODE_DPAD_DOWN: return "ArrowDown";
      case KeyEvent.KEYCODE_DPAD_LEFT: return "ArrowLeft";
      case KeyEvent.KEYCODE_DPAD_RIGHT: return "ArrowRight";
      case KeyEvent.KEYCODE_PAGE_UP: return "PageUp";
      case KeyEvent.KEYCODE_PAGE_DOWN: return "PageDown";
      case KeyEvent.KEYCODE_MOVE_HOME: return "Home";
      case KeyEvent.KEYCODE_MOVE_END: return "End";
      case KeyEvent.KEYCODE_GRAVE: return "Backtick";
    }
    if (k >= KeyEvent.KEYCODE_A && k <= KeyEvent.KEYCODE_Z) return "" + (char) ('A' + k - KeyEvent.KEYCODE_A);
    if (k >= KeyEvent.KEYCODE_0 && k <= KeyEvent.KEYCODE_9) return "" + (char) ('0' + k - KeyEvent.KEYCODE_0);
    if (k >= KeyEvent.KEYCODE_F1 && k <= KeyEvent.KEYCODE_F12) return "F" + (k - KeyEvent.KEYCODE_F1 + 1);
    return null;
  }
  boolean key(int k, KeyEvent e, boolean down) {
    String n = name(k); int c = e.getUnicodeChar(e.getMetaState() & ~(KeyEvent.META_CTRL_MASK | KeyEvent.META_ALT_MASK));
    if (n == null && c < 32) return false;
    if (n != null) tell("key", (e.isCtrlPressed() ? "Ctrl+" : "") + (e.isShiftPressed() ? "Shift+" : "") + (e.isAltPressed() ? "Alt+" : "") + n + (down ? " down" : " up"));
    if (down && c >= 32 && !e.isCtrlPressed() && !e.isAltPressed()) tell("text", new String(Character.toChars(c)));
    return true;
  }
  @Override public boolean onKeyDown(int k, KeyEvent e) { return key(k, e, true) || super.onKeyDown(k, e); }
  @Override public boolean onKeyUp(int k, KeyEvent e) { return key(k, e, false) || super.onKeyUp(k, e); }
}
