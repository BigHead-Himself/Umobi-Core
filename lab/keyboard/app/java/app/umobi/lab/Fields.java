package app.umobi.lab;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.text.Editable;
import android.text.TextWatcher;
import android.webkit.ConsoleMessage;
import android.webkit.WebChromeClient;
import android.webkit.WebView;
import android.widget.EditText;
import android.widget.LinearLayout;

/** A stock text field and one in a web page, which say what is in them. --es focus field|page|secret [--ez overlay true] */
public class Fields extends Activity {
  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); LinearLayout l = new LinearLayout(this); l.setOrientation(LinearLayout.VERTICAL); l.setPadding(20, 120, 20, 20); l.setBackgroundColor(0xff202028);
    EditText e = field("field", 0x20001), s = field("secret", 0x81); l.addView(e); l.addView(s);
    WebView w = new WebView(this); w.getSettings().setJavaScriptEnabled(true); w.setFocusable(true); w.setFocusableInTouchMode(true);
    w.setWebChromeClient(new WebChromeClient() { @Override public boolean onConsoleMessage(ConsoleMessage m) { Match.log("page says " + m.message()); return true; } });
    w.loadDataWithBaseURL("https://localhost/", "<body style='background:#202028'><textarea id=t rows=4 style='width:95%;font-size:18px'></textarea><script>t.oninput=()=>console.log(JSON.stringify(t.value));t.onkeydown=e=>{if(e.ctrlKey)console.log('hotkey ctrl+'+e.key)}</script>", "text/html", "utf-8", null);
    l.addView(w, new LinearLayout.LayoutParams(-1, 0, 1)); setContentView(l);
    String f = getIntent().getStringExtra("focus"); if ("page".equals(f)) w.postDelayed(() -> { w.requestFocus(); w.evaluateJavascript("t.focus()", null); }, 900); else ("secret".equals(f) ? s : e).requestFocus();
    if (getIntent().getBooleanExtra("overlay", false)) startService(new Intent(this, Overlay.class));
  }
  EditText field(String name, int type) {
    EditText e = new EditText(this); e.setHint(name); e.setInputType(type); e.setTextColor(0xffffffff); e.setHintTextColor(0xff888899);
    e.addTextChangedListener(new TextWatcher() {
      public void beforeTextChanged(CharSequence s, int a, int c, int d) {} public void onTextChanged(CharSequence s, int a, int c, int d) {}
      public void afterTextChanged(Editable s) { Match.log(name + " says \"" + s.toString().replace("\n", "\\n") + "\""); }
    });
    return e;
  }
  @Override public void onWindowFocusChanged(boolean f) { super.onWindowFocusChanged(f); Match.log("fields' window focus " + f); }
}
