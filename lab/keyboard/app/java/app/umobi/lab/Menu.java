package app.umobi.lab;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/** A small menu, the same one wherever it is shown. */
final class Menu {
  static final String[] ITEMS = {"Regards, Umobi", "✓ done", "é ñ € 漢字 😀", "Close"};
  final RectF at = new RectF(); final float d; final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
  Menu(float density) { d = density; }
  /** Near the point, inside the screen. */
  void place(float x, float y, float w, float h) { float mw = 190 * d, mh = 44 * d * ITEMS.length + 12 * d; x = Math.max(8 * d, Math.min(x - mw / 2, w - mw - 8 * d)); y = Math.max(30 * d, Math.min(y - mh / 2, h - mh - 8 * d)); at.set(x, y, x + mw, y + mh); }
  int item(float x, float y) { return at.contains(x, y) ? Math.min(ITEMS.length - 1, Math.max(0, (int) ((y - at.top - 6 * d) / (44 * d)))) : -1; }
  void draw(Canvas c) {
    p.setColor(0xff1c1a28); c.drawRoundRect(at, 12 * d, 12 * d, p); p.setTextSize(15 * d);
    for (int i = 0; i < ITEMS.length; i++) { float y = at.top + 6 * d + 44 * d * i; p.setColor(i == ITEMS.length - 1 ? 0xff3a3650 : 0xff8a63ff); c.drawRoundRect(at.left + 6 * d, y + 3 * d, at.right - 6 * d, y + 41 * d, 8 * d, 8 * d, p); p.setColor(0xffffffff); c.drawText(ITEMS[i], at.left + 16 * d, y + 27 * d, p); }
  }
}
