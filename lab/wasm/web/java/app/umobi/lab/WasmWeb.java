package app.umobi.lab;

import android.app.Activity;
import android.os.Bundle;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/** Runs guest.wasm in the system's web engine, whose compiler also makes machine code on 32-bit phones (Cranelift doesn't). Prints the same as lab-wasm. */
public class WasmWeb extends Activity {
  long bytes;
  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); WebView w = new WebView(this); w.getSettings().setJavaScriptEnabled(true); w.addJavascriptInterface(this, "Lab"); setContentView(w);
    w.setWebViewClient(new WebViewClient() {
      @Override public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
        String p = r.getUrl().getPath().substring(1);
        try { return new WebResourceResponse(p.endsWith(".wasm") ? "application/wasm" : "text/html", null, getAssets().open(p)); } catch (Exception e) { return new WebResourceResponse("text/plain", "utf-8", 404, "none", null, null); }
      }
    });
    w.loadUrl("https://lab.invalid/index.html");
  }
  @JavascriptInterface public void log(String s) { android.util.Log.i("UMOBI", s); }
  /** A frame that crosses from the page to the app, one character for each byte. */
  @JavascriptInterface public int put(String s) { byte[] b = s.getBytes(java.nio.charset.StandardCharsets.ISO_8859_1); bytes += b.length; return b.length; }
}
