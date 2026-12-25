package app.umobi.lab;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Region;
import android.inputmethodservice.InputMethodService;
import android.os.SystemClock;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.nio.charset.StandardCharsets;

/** A keyboard for other apps: letters, a strip with modifiers, hotstrings, and a menu that comes up anywhere on the screen without any permission:
 *  its window is as large as the screen, but only the keys (and the menu while it is there) take touches, and the app is told that only the keys cover it. */
public class Umokey extends InputMethodService {
  static final String[] ROWS = {"qwertyuiop", "asdfghjkl<", "zxcvbnm,.\n", "          "}; static final String[] STRIP = {"Ctrl", "Alt", "Shift", "Tab", "Menu", "Hide"};
  Keys keys; long asked; int meta; boolean secret;

  @Override public void onCreate() { super.onCreate(); Match.log("keyboard created " + (SystemClock.uptimeMillis() - android.os.Process.getStartUptimeMillis()) + " ms after its process started"); }
  @Override public View onCreateInputView() { return keys = new Keys(); }
  @Override public void onStartInputView(EditorInfo e, boolean again) {
    super.onStartInputView(e, again); asked = SystemClock.uptimeMillis(); Match.typed(0); meta = 0; int v = e.inputType & 0xfff; secret = v == 0x81 || v == 0x91 || v == 0xe1 || v == 0x12;
    ViewGroup.LayoutParams p = keys.getLayoutParams(); p.height = getResources().getDisplayMetrics().heightPixels; keys.setLayoutParams(p); keys.menu = null; keys.invalidate(); Match.log("field in " + e.packageName + (secret ? ", secret" : ""));
  }
  @Override public void onUpdateSelection(int a, int b, int c, int d, int e, int f) { super.onUpdateSelection(a, b, c, d, e, f); if (c != a + 1 && c != a) Match.typed(0); }
  @Override public void onComputeInsets(Insets i) {
    super.onComputeInsets(i); if (keys == null || keys.getHeight() == 0) return; int top = keys.top(), at[] = new int[2]; keys.getLocationInWindow(at);
    i.contentTopInsets = i.visibleTopInsets = at[1] + top; i.touchableInsets = Insets.TOUCHABLE_INSETS_REGION;
    if (keys.menu != null) i.touchableRegion.set(0, 0, keys.getWidth(), at[1] + keys.getHeight()); else i.touchableRegion.set(0, at[1] + top, keys.getWidth(), at[1] + keys.getHeight());
  }
  @Override public boolean onEvaluateFullscreenMode() { return false; }
  @Override public boolean onEvaluateInputViewShown() { super.onEvaluateInputViewShown(); return true; }   // also with a real keyboard attached

  void key(int c, long touched) {
    InputConnection ic = getCurrentInputConnection(); if (ic == null) return; long t = System.nanoTime();
    if (meta != 0) {                                        // a hotkey: sent as a real key with its modifiers
      KeyEvent[] ev = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getEvents(new char[]{(char) c}); long now = SystemClock.uptimeMillis(); int code = ev[0].getKeyCode();
      for (int a = 0; a < 2; a++) ic.sendKeyEvent(new KeyEvent(now, now, a, code, 0, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, KeyEvent.FLAG_SOFT_KEYBOARD)); Match.log("hotkey " + KeyEvent.keyCodeToString(code) + " meta " + Integer.toHexString(meta)); meta = 0; keys.invalidate(); return;
    }
    if (c == '<') { ic.deleteSurroundingText(1, 0); Match.typed(0); return; }
    byte[] r = secret ? null : Match.typed(c); long m = System.nanoTime();
    if (r != null) { ic.beginBatchEdit(); ic.deleteSurroundingText(r[0], 0); ic.commitText(new String(r, 1, r.length - 1, StandardCharsets.UTF_8), 1); ic.endBatchEdit(); } else ic.commitText(new String(Character.toChars(c)), 1);
    Match.log(String.format(java.util.Locale.ROOT, "key %s: matched in %.3f ms, handed over in %.2f ms, %d ms after the touch%s", c == '\n' ? "enter" : new String(Character.toChars(c)), (m - t) / 1e6, (System.nanoTime() - m) / 1e6, SystemClock.uptimeMillis() - touched, r != null ? ", replaced" : ""));
  }

  class Keys extends View {
    final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG); final float d = getResources().getDisplayMetrics().density; Menu menu;
    Keys() { super(Umokey.this); }
    /** Where the keys end: above the system's bar, and inside the window. */
    int bottom() { int at[] = new int[2]; getLocationInWindow(at); android.view.WindowInsets i = getRootWindowInsets(); return Math.min(getHeight(), getRootView().getHeight() - at[1]) - (i == null ? 0 : i.getInsets(android.view.WindowInsets.Type.systemBars()).bottom); }
    int top() { return bottom() - Math.round(5 * 46 * d); }
    @Override protected void onDraw(Canvas c) {
      float w = getWidth(), k = w / 10, h = 46 * d, y = top(); int[] spot = new int[2]; getLocationOnScreen(spot); p.setColor(0xff14121a); c.drawRect(0, y, w, getHeight(), p); p.setTextAlign(Paint.Align.CENTER); p.setTextSize(15 * d);
      for (int i = 0; i < 6; i++) { p.setColor(i < 3 && (meta & META[i]) != 0 ? 0xff8a63ff : 0xff302c44); c.drawRoundRect(w / 6 * i + 2 * d, y + 2 * d, w / 6 * (i + 1) - 2 * d, y + h - 2 * d, 7 * d, 7 * d, p); p.setColor(0xffffffff); c.drawText(STRIP[i], w / 6 * (i + .5f), y + h * .62f, p); }
      p.setTextSize(20 * d);
      for (int r = 0; r < 4; r++) for (int i = 0; i < 10; i++) { char q = ROWS[r].charAt(i); if (r == 3 && i > 0) break; float x = r == 3 ? k * 2 : k * i, x2 = r == 3 ? k * 8 : k * (i + 1), t = y + h * (r + 1); p.setColor(0xff262336); c.drawRoundRect(x + 2 * d, t + 2 * d, x2 - 2 * d, t + h - 2 * d, 7 * d, 7 * d, p); p.setColor(0xffece9f5); c.drawText(q == '<' ? "⌫" : q == '\n' ? "⏎" : q == ' ' ? "space" : "" + q, (x + x2) / 2, t + h * .66f, p); }
      p.setTextAlign(Paint.Align.LEFT); if (menu != null) menu.draw(c); if (asked != 0) { Match.log("keys drawn " + (SystemClock.uptimeMillis() - asked) + " ms after the field asked; they start at " + (y + spot[1])); asked = 0; }
    }
    @Override public boolean onTouchEvent(MotionEvent e) {
      if (e.getActionMasked() != MotionEvent.ACTION_DOWN) return true; float x = e.getX(), y = e.getY() - top(), h = 46 * d;
      if (menu != null) {
        int i = menu.item(x, e.getY()); if (i >= 0 && i < Menu.ITEMS.length - 1) getCurrentInputConnection().commitText(Menu.ITEMS[i], 1); Match.log("menu: " + (i < 0 ? "outside" : Menu.ITEMS[i])); menu = null; invalidate(); requestLayout(); return true;
      }
      int row = (int) (y / h); if (y < 0) return false;
      if (row == 0) {
        int i = (int) (x / (getWidth() / 6f)); if (i < 3) { meta ^= META[i]; invalidate(); } else if (i == 3) key('\t', e.getEventTime()); else if (i == 5) requestHideSelf(0);
        else { menu = new Menu(d); menu.place(getWidth() * .5f, getHeight() * .3f, getWidth(), getHeight()); invalidate(); requestLayout(); long t = e.getEventTime(); getViewTreeObserver().registerFrameCommitCallback(() -> Match.log("menu on the screen " + (SystemClock.uptimeMillis() - t) + " ms after the touch")); }
      } else key(row >= 4 ? ' ' : ROWS[row - 1].charAt(Math.min(9, (int) (x / (getWidth() / 10f)))), e.getEventTime());
      return true;
    }
  }
  static final int[] META = {KeyEvent.META_CTRL_ON | KeyEvent.META_CTRL_LEFT_ON, KeyEvent.META_ALT_ON | KeyEvent.META_ALT_LEFT_ON, KeyEvent.META_SHIFT_ON | KeyEvent.META_SHIFT_LEFT_ON};
}
