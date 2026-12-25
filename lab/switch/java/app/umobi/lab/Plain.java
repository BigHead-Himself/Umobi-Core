package app.umobi.lab;

import android.animation.ValueAnimator;
import android.app.Activity;
import android.app.ActivityOptions;
import android.content.Intent;
import android.graphics.RectF;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;

/** A zooms into its box, starts B when the box fills the screen, and B goes on from the very same picture.
 *  am start -n app.umobi.lab.a/app.umobi.lab.Plain --es way same --es to NoPreview [--ez back true] [--ei wait ms before the zoom]
 *  way: task (another task, the system's animation), task0 (another task, asking for no animation),
 *       same (B's screen inside A's own task, no animation), grow (B grows out of the box, drawn by the system). */
public class Plain extends Activity {
  Scene scene; String who, other; boolean guest;

  @Override protected void onCreate(Bundle b) {
    super.onCreate(b);
    who = getPackageName().endsWith(".a") ? "A" : "B"; other = who.equals("A") ? "app.umobi.lab.b" : "app.umobi.lab.a";
    guest = getIntent().getBooleanExtra("guest", false); Scene.log(who, "onCreate, task " + getTaskId() + ",");
    if (guest) quiet();
    getWindow().getAttributes().layoutInDisplayCutoutMode = 3;               // always: under the camera hole too
    scene = new Scene(this, who, guest ? 1 : 0); setContentView(scene);
    if (Build.VERSION.SDK_INT >= 30) { getWindow().setDecorFitsSystemWindows(false); WindowInsetsController c = getWindow().getInsetsController(); if (c != null) { c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE); c.hide(WindowInsets.Type.systemBars()); } }
    else getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
    if (guest) { if (getIntent().getBooleanExtra("back", false)) scene.postDelayed(this::back, 900); }
    else if (getIntent().hasExtra("way")) scene.postDelayed(getIntent().getStringExtra("way").equals("grow") ? this::go : this::zoom, getIntent().getIntExtra("wait", 700));
  }
  @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); setIntent(i); guest = true; quiet(); scene.z = 1; scene.first = true; scene.invalidate(); Scene.log(who, "onNewIntent"); if (i.getBooleanExtra("back", false)) scene.postDelayed(this::back, 900); }
  /** Back to the other app: by closing this screen, or by bringing the other one to the front, as on the way here. */
  void back() {
    Scene.log(who, "back"); if (!"start".equals(getIntent().getStringExtra("how"))) { finish(); quiet(); return; }
    startActivity(new Intent().setClassName(other, getIntent().getStringExtra("from")).putExtra("guest", true).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_NO_ANIMATION), ActivityOptions.makeCustomAnimation(this, 0, 0).toBundle()); quiet();
  }
  void zoom() { ValueAnimator a = ValueAnimator.ofFloat(0, 1); a.setDuration(400); a.addUpdateListener(x -> { scene.z = (float) x.getAnimatedValue(); if (scene.z >= 1) scene.post(this::go); }); a.start(); }
  @SuppressWarnings("deprecation") void quiet() {
    if (Build.VERSION.SDK_INT >= 34) { overrideActivityTransition(OVERRIDE_TRANSITION_OPEN, 0, 0); overrideActivityTransition(OVERRIDE_TRANSITION_CLOSE, 0, 0); } else overridePendingTransition(0, 0);
  }
  @SuppressWarnings("deprecation") void go() {
    String way = getIntent().getStringExtra("way"), to = getIntent().getStringExtra("to"); Bundle o = null;
    Intent i = new Intent().setClassName(other, "app.umobi.lab." + (to == null ? "Plain" : to)).putExtra("guest", true).putExtra("back", getIntent().getBooleanExtra("back", false)).putExtra("how", getIntent().getStringExtra("how")).putExtra("from", getClass().getName());
    if (!way.equals("same")) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);   // an open B gets onNewIntent
    if (way.equals("task0") || way.equals("same")) { i.addFlags(Intent.FLAG_ACTIVITY_NO_ANIMATION); o = ActivityOptions.makeCustomAnimation(this, 0, 0).toBundle(); }
    if (way.equals("grow")) { RectF r = Scene.box(0, scene.getWidth(), scene.getHeight()); o = ActivityOptions.makeScaleUpAnimation(scene, (int) r.left, (int) r.top, (int) r.width(), (int) r.height()).toBundle(); }
    Scene.log(who, "startActivity"); startActivity(i, o); if (way.equals("task0") || way.equals("same")) quiet();
  }
  @Override protected void onResume() { super.onResume(); Scene.log(who, "onResume"); }
  @Override protected void onPause() { super.onPause(); Scene.log(who, "onPause"); }
  @Override protected void onStop() { super.onStop(); Scene.log(who, "onStop"); }
}
