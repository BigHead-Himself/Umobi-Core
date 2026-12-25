package app.umobi.lab;

import android.app.Activity;
import android.graphics.Insets;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.File;
import java.io.FileOutputStream;
import java.util.List;

/** The page of lab/tsb in an app of its own, so that it can be tried without the PC.
 *  Extras: edge=left|right|top|bottom, exclude=false (don't ask the system to keep its edge swipes off the shelf), full=true (hide the system bars). */
public class TsbActivity extends Activity {
  WebView web; boolean exclude = true; volatile String insets = "{}";

  @Override protected void onCreate(Bundle b) {
    super.onCreate(b);
    WebView.setWebContentsDebuggingEnabled(true);
    web = new WebView(this);
    web.getSettings().setJavaScriptEnabled(true); web.getSettings().setDomStorageEnabled(true); web.getSettings().setTextZoom(100);
    web.setBackgroundColor(0xff14121a); web.setOverScrollMode(View.OVER_SCROLL_NEVER); web.setHapticFeedbackEnabled(false);
    web.addJavascriptInterface(this, "Lab");
    web.setWebViewClient(new WebViewClient() {
      @Override public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
        String p = r.getUrl().getPath().substring(1); if (p.isEmpty()) p = "index.html";
        try { return new WebResourceResponse(p.endsWith(".js") ? "text/javascript" : "text/html", "utf-8", getAssets().open(p)); }
        catch (Exception e) { return new WebResourceResponse("text/plain", "utf-8", 404, "none", null, null); }
      }
    });
    setContentView(web);
    web.setOnApplyWindowInsetsListener((v, i) -> {
      if (Build.VERSION.SDK_INT >= 30) {
        Insets bars = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()), g = i.getInsets(WindowInsets.Type.systemGestures()), m = i.getInsets(WindowInsets.Type.mandatorySystemGestures());
        insets = "{\"bars\":[" + s(bars) + "],\"gestures\":[" + s(g) + "],\"mandatory\":[" + s(m) + "],\"density\":" + getResources().getDisplayMetrics().density + "}";
        v.setPadding(0, 0, 0, 0); ((View) v.getParent()).setPadding(bars.left, bars.top, bars.right, bars.bottom);
      }
      return i;
    });
    start();
  }
  static String s(Insets i) { return i.left + "," + i.top + "," + i.right + "," + i.bottom; }
  @Override protected void onNewIntent(android.content.Intent i) { super.onNewIntent(i); setIntent(i); start(); }
  void start() {
    exclude = getIntent().getBooleanExtra("exclude", true); String e = getIntent().getStringExtra("edge");
    if (Build.VERSION.SDK_INT >= 30) {
      WindowInsetsController c = getWindow().getInsetsController();
      if (c != null && getIntent().getBooleanExtra("full", false)) { c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE); c.hide(WindowInsets.Type.systemBars()); }
      else if (c != null) c.show(WindowInsets.Type.systemBars());
    }
    web.loadUrl("https://lab.invalid/index.html" + (e == null ? "" : "?edge=" + e));
  }

  @JavascriptInterface public void save(String name, String text) {
    try (FileOutputStream f = new FileOutputStream(new File(getExternalFilesDir(null), name.replaceAll("[^A-Za-z0-9 ._-]", "_")))) { f.write(text.getBytes("utf-8")); } catch (Exception e) { throw new RuntimeException(e); }
  }
  /** Where the page is on the screen, in pixels, and what the system keeps for itself at the edges. */
  @JavascriptInterface public String place() {
    int[] at = new int[2]; web.getLocationOnScreen(at); return "{\"x\":" + at[0] + ",\"y\":" + at[1] + ",\"w\":" + web.getWidth() + ",\"h\":" + web.getHeight() + ",\"insets\":" + insets + "}";
  }
  /** The shelf's rectangle in CSS pixels: asks the system not to take swipes that begin on it (Android 10+, at most 200 dp per side edge). */
  @JavascriptInterface public void shelf(double x, double y, double w, double h) {
    if (Build.VERSION.SDK_INT < 29) return; float d = getResources().getDisplayMetrics().density;
    Rect r = new Rect((int) (x * d), (int) (y * d), (int) ((x + w) * d), (int) ((y + h) * d));
    runOnUiThread(() -> web.setSystemGestureExclusionRects(exclude ? List.of(r) : List.of()));
  }
}
