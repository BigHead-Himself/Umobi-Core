package app.umobi.lab;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.InputMethod;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.SurroundingText;
import java.nio.charset.StandardCharsets;

/** With the accessibility permission: hotstrings while the user keeps their own keyboard (Android 13+), the app in front, keys of a real keyboard, a menu over other apps. */
public class Helper extends AccessibilityService {
  View button;
  @Override protected void onServiceConnected() { Match.log("helper connected"); button = Overlay.button(this, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY); }
  @Override public void onAccessibilityEvent(AccessibilityEvent e) {
    if (e.getEventType() == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) Match.log("in front: " + e.getPackageName() + " " + (SystemClock.uptimeMillis() - e.getEventTime()) + " ms late"); }
  @Override public void onInterrupt() {}
  @Override protected boolean onKeyEvent(KeyEvent e) { if (e.getAction() == 0) Match.log("helper sees key " + KeyEvent.keyCodeToString(e.getKeyCode()) + " meta " + Integer.toHexString(e.getMetaState())); return false; }
  @Override public void onDestroy() { super.onDestroy(); WindowManager m = getSystemService(WindowManager.class); if (button != null) m.removeView(button); View v = Overlay.kept.remove(this); if (v != null) m.removeView(v); }

  String last = "";
  @Override public InputMethod onCreateInputMethod() {
    return new InputMethod(this) {
      @Override public void onStartInput(EditorInfo e, boolean again) { super.onStartInput(e, again); last = ""; Match.log("helper: field in " + e.packageName + " type " + Integer.toHexString(e.inputType)); }
      @Override public void onUpdateSelection(int a, int b, int s, int e, int cs, int ce) {
        long t = System.nanoTime(); AccessibilityInputConnection ic = getCurrentInputConnection(); if (ic == null || s != e || secret()) return; SurroundingText q = ic.getSurroundingText(24, 0, 0); if (q == null) { hand.removeCallbacksAndMessages(null); hand.postDelayed(Helper.this::ask, 40); return; }
        if (getApplicationInfo() != null && (getApplicationInfo().flags & 2) != 0) Match.log("helper: selection " + s + ", text before it \"" + q.getText().subSequence(0, q.getSelectionStart()) + "\""); look(q.getText().subSequence(0, q.getSelectionStart()).toString(), t);
      }
    };
  }
  final android.os.Handler hand = new android.os.Handler(android.os.Looper.getMainLooper());
  /** Web pages don't tell the connection their text; their description for screen readers does, a little later. */
  void ask() {
    long t = System.nanoTime(); android.view.accessibility.AccessibilityNodeInfo n = findFocus(android.view.accessibility.AccessibilityNodeInfo.FOCUS_INPUT); if (n == null || n.isPassword()) { Match.log("helper: no field found"); return; }
    n.refresh(); CharSequence s = n.getText(); int at = n.getTextSelectionEnd(); Match.log(String.format(java.util.Locale.ROOT, "helper: the description says \"%s\", caret %d, asked in %.1f ms", s, at, (System.nanoTime() - t) / 1e6)); if (s != null && at >= 0 && at <= s.length()) look(s.subSequence(0, at).toString(), t);
  }
  /** Looks at the text before the caret, and replaces its last word if it is a hotstring. */
  void look(String now, long t) {
    if (now.isEmpty() || now.equals(last)) return; last = now; int i = now.length() - 1; if (Character.isLetterOrDigit(now.charAt(i))) return; InputMethod.AccessibilityInputConnection ic = getInputMethod().getCurrentInputConnection(); if (ic == null) return;
    int w = i; while (w > 0 && Character.isLetterOrDigit(now.charAt(w - 1))) w--; Match.typed(0); byte[] r = null; for (int k = w; k <= i; k++) r = Match.typed(now.charAt(k)); if (r == null) return;
    ic.deleteSurroundingText(r[0] + 1, 0); ic.commitText(new String(r, 1, r.length - 1, StandardCharsets.UTF_8), 1, null); Match.log(String.format(java.util.Locale.ROOT, "helper replaced a hotstring in %.2f ms", (System.nanoTime() - t) / 1e6));
  }
  /** Password fields: nothing is read and nothing is replaced. */
  boolean secret() { EditorInfo i = getInputMethod().getCurrentInputEditorInfo(); int c = i == null ? 0 : i.inputType & 0xf, v = i == null ? 0 : i.inputType & 0xff0; return c == 1 && (v == 0x80 || v == 0x90 || v == 0xe0) || c == 2 && v == 0x10; }
  void insert(String s) { InputMethod m = getInputMethod(); if (m != null && m.getCurrentInputConnection() != null) m.getCurrentInputConnection().commitText(s, 1, null); }
}
