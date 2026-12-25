package app.umobi.lab;

import android.app.Activity;
import android.os.Build;
import android.os.Bundle;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;

/** One page drawn by Rust on the whole screen.
 *  am start -n app.umobi.lab.shell/app.umobi.lab.Page [--es page phone|moving|shell] [--es backend vulkan|gl|vulkan-late|vulkan-mailbox] [--ez keyboard true] */
public class Page extends Activity {
  RustView view;
  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); String page = getIntent().getStringExtra("page"), backend = getIntent().getStringExtra("backend");
    view = new RustView(this, page == null ? "phone" : page, backend == null ? "" : backend); setContentView(view); view.requestFocus();
    if (Build.VERSION.SDK_INT >= 30) {
      getWindow().getAttributes().layoutInDisplayCutoutMode = 3; getWindow().setDecorFitsSystemWindows(false);
      WindowInsetsController c = getWindow().getInsetsController(); c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE); c.hide(WindowInsets.Type.systemBars());
    }
    if (getIntent().getBooleanExtra("keyboard", false)) view.postDelayed(() -> getSystemService(InputMethodManager.class).showSoftInput(view, 0), 600);
  }
  @Override protected void onPause() { super.onPause(); RustView.paused(view.to, 1); }
  @Override protected void onResume() { super.onResume(); RustView.paused(view.to, 0); }
  @Override protected void onDestroy() { super.onDestroy(); RustView.end(view.to); }
}
