package app.umobi;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Notification;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.graphics.Color;
import android.media.MediaPlayer;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;
import android.webkit.MimeTypeMap;
import android.widget.TextView;
import android.widget.LinearLayout;
import android.widget.ImageView;
import android.widget.FrameLayout;
import android.widget.Toast;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;

/** The one page of an Umobi app.
 *  For tests: am start -n <package>/app.umobi.Umobi [--es how empty] [--ez ask false] [--es open calendar/explore] */
public class Umobi extends Activity implements RustView.Does {
  RustView view; FrameLayout around; View waits; TextView says; MediaPlayer player; int notes; WindowInsets last;
  static boolean drawn;   // the page of this process has been seen
  static long copied;     // when the clipboard got what Rust knows of

  /** The folder that all Umobi apps share, once the user has allowed it; until then one of its own. */
  File folder() {
    File f = shares() ? new File(Environment.getExternalStorageDirectory(), "Umobi") : new File(getFilesDir(), "Umobi");
    f.mkdirs(); return f;
  }
  static boolean shares() { return Build.VERSION.SDK_INT >= 30 && Environment.isExternalStorageManager(); }

  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); RustView.page = this; String how = getIntent().getStringExtra("how");
    around = new FrameLayout(this); around.setBackgroundColor(Color.rgb(20, 23, 31)); view = new RustView(this); around.addView(view); setContentView(around); view.requestFocus();
    if (!drawn) around.addView(waits = icon());
    if (Build.VERSION.SDK_INT >= 30) {
      getWindow().getAttributes().layoutInDisplayCutoutMode = 3; getWindow().setDecorFitsSystemWindows(false);
      getWindow().setStatusBarColor(0); getWindow().setNavigationBarColor(0);
    }
    around.setOnApplyWindowInsetsListener((v, i) -> { last = i; fit(); return i; });
    if (Build.VERSION.SDK_INT >= 33) getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, () -> RustView.tell("back", ""));
    SharedPreferences p = getSharedPreferences("umobi", 0);
    RustView.start(RustView.bytes(folder().getAbsolutePath()), RustView.bytes(shares() ? getFilesDir().getAbsolutePath() : ""), RustView.bytes(how == null ? "" : how));
    light(getResources().getConfiguration()); asked(getIntent());
    if (Build.VERSION.SDK_INT >= 30 && !Environment.isExternalStorageManager() && !p.getBoolean("asked", false) && getIntent().getBooleanExtra("ask", true)) {
      p.edit().putBoolean("asked", true).apply();
      new AlertDialog.Builder(this).setTitle("One folder for all Umobi apps").setMessage("Umobi apps read and write the same files in the folder Umobi of this phone. Android only allows that with access to all files. Without it, this app keeps to a folder of its own.")
        .setPositiveButton("Allow", (d, w) -> startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:" + getPackageName()))))
        .setNegativeButton("Keep to its own", null).show();
    }
  }

  /** What is there until the page has drawn itself for the first time. Without it, the page would be black meanwhile. */
  View icon() {
    LinearLayout l = new LinearLayout(this); l.setOrientation(LinearLayout.VERTICAL); l.setGravity(Gravity.CENTER); l.setBackgroundColor(Color.rgb(20, 23, 31));
    int n = Math.round(88 * getResources().getDisplayMetrics().density), w = LinearLayout.LayoutParams.WRAP_CONTENT;
    ImageView i = new ImageView(this); i.setImageDrawable(getApplicationInfo().loadIcon(getPackageManager())); l.addView(i, new LinearLayout.LayoutParams(n, n));
    TextView t = says = new TextView(this); t.setGravity(Gravity.CENTER); t.setText("The first start takes a moment"); t.setTextColor(Color.rgb(150, 156, 170)); t.setPadding(0, n / 4, 0, 0); t.setVisibility(View.INVISIBLE); l.addView(t, new LinearLayout.LayoutParams(w, w));
    t.postDelayed(() -> t.setVisibility(View.VISIBLE), 4000);
    return l;
  }

  /** The page goes as far as the bars of the system, the hole of the camera and the phone's own keyboard. */
  void fit() {
    if (last == null) return;
    int l, t, r, b;
    if (Build.VERSION.SDK_INT >= 30) { android.graphics.Insets i = last.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime()); l = i.left; t = i.top; r = i.right; b = i.bottom; }
    else { l = last.getSystemWindowInsetLeft(); t = last.getSystemWindowInsetTop(); r = last.getSystemWindowInsetRight(); b = last.getSystemWindowInsetBottom(); }
    around.setPadding(l, t, r, b);
  }

  /** A link to an area, such as https://calendar.umobi.org/open/explore, or a test's word. */
  void asked(Intent i) {
    String o = i.getStringExtra("open"); Uri u = i.getData();
    if (u != null && u.getHost() != null) { String app = u.getHost().split("\\.")[0]; java.util.List<String> p = u.getPathSegments(); o = app + "/" + (p.size() > 1 ? p.get(1) : ""); }
    if (o != null) RustView.tell("open", o);
  }
  @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); asked(i); }

  void light(Configuration c) { RustView.tell("light", (c.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES ? "off" : "on"); }
  @Override public void onConfigurationChanged(Configuration c) { super.onConfigurationChanged(c); light(c); }
  @Override protected void onPause() { super.onPause(); RustView.tell("pause", "on"); }
  @Override protected void onResume() { super.onResume(); RustView.page = this; RustView.tell("pause", "off"); }
  @Override protected void onDestroy() { super.onDestroy(); if (RustView.page == this) RustView.page = null; }
  @Override public void onBackPressed() { RustView.tell("back", ""); }
  @Override public void onWindowFocusChanged(boolean on) {
    super.onWindowFocusChanged(on); if (!on) return;
    // Android only shows the clipboard to whoever is in front, and tells its user who reads it: so only that there is something new.
    long t = when(); if (t != copied) { copied = t; RustView.tell("copied", ""); }
  }
  long when() { ClipDescription d = getSystemService(ClipboardManager.class).getPrimaryClipDescription(); return d == null ? 0 : d.getTimestamp(); }
  @Override public byte[] clip() {
    ClipData c = getSystemService(ClipboardManager.class).getPrimaryClip(); CharSequence s = c == null || c.getItemCount() == 0 ? null : c.getItemAt(0).coerceToText(this);
    return s == null || s.length() == 0 ? null : RustView.bytes(s.toString());
  }

  @Override public void does(String what, byte[] with) {
    String s = what.equals("sound") ? "" : new String(with, StandardCharsets.UTF_8);
    switch (what) {
      case "open": open(s); break;
      case "copy": getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Umobi", s)); copied = when(); break;
      case "notify": say(s.split("\n", 2)); break;
      case "sound": sound(with); break;
      case "buzz": view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS); break;
      case "keyboard": keyboard(s.equals("on")); break;
      case "around": around(s.split("\n")); break;
      case "leave": moveTaskToBack(true); break;
      case "fails": if (waits == null) around.addView(waits = icon()); says.setText(s); says.setVisibility(View.VISIBLE); break;
    }
  }

  void open(String s) {
    Intent i = new Intent(Intent.ACTION_VIEW);
    if (s.matches("[a-zA-Z][a-zA-Z0-9+.-]+:.*")) {
      i.setData(Uri.parse(s)); String host = i.getData().getHost();
      // A link to another Umobi app goes to that app, also while no site confirms the links.
      if (host != null && host.endsWith(".umobi.org")) i.setPackage("app.umobi." + host.substring(0, host.indexOf('.'))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
    }
    else {
      String n = s.substring(s.lastIndexOf('.') + 1).toLowerCase(), type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(n);
      i.setDataAndType(Files.uri(this, new File(s)), type == null ? "*/*" : type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
    }
    try { startActivity(i); } catch (ActivityNotFoundException e) { Toast.makeText(this, "No app here opens this", Toast.LENGTH_SHORT).show(); }
  }

  void say(String[] s) {
    if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != 0) { requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 1); }
    NotificationManager m = getSystemService(NotificationManager.class); m.createNotificationChannel(new NotificationChannel("umobi", "Umobi", NotificationManager.IMPORTANCE_DEFAULT));
    m.notify(++notes, new Notification.Builder(this, "umobi").setSmallIcon(getApplicationInfo().icon).setContentTitle(s[0]).setContentText(s.length > 1 ? s[1] : "").setAutoCancel(true)
      .setContentIntent(android.app.PendingIntent.getActivity(this, 0, new Intent(this, Umobi.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), android.app.PendingIntent.FLAG_IMMUTABLE)).build());
  }

  void sound(byte[] wav) {
    try {
      if (player != null) { player.release(); player = null; }
      File f = new File(getCacheDir(), "sound.wav"); try (FileOutputStream o = new FileOutputStream(f)) { o.write(wav); }
      player = new MediaPlayer(); player.setDataSource(f.getPath()); player.prepare(); player.start();
    } catch (java.io.IOException | IllegalStateException e) { android.util.Log.w("UMOBI", "no sound: " + e); }
  }

  void keyboard(boolean on) {
    InputMethodManager m = getSystemService(InputMethodManager.class); view.writes = on; view.requestFocus(); m.restartInput(view);
    if (on) m.showSoftInput(view, 0); else m.hideSoftInputFromWindow(view.getWindowToken(), 0);
  }

  /** Rust says this with its first picture, and whenever the theme changes. */
  void around(String[] s) {
    drawn = true; if (waits != null) { View w = waits; waits = null; w.postDelayed(() -> around.removeView(w), 120); }
    around.setBackgroundColor(Color.parseColor(s[0])); boolean light = s.length > 1 && s[1].equals("true");
    if (Build.VERSION.SDK_INT >= 30) { int m = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS; getWindow().getInsetsController().setSystemBarsAppearance(light ? m : 0, m); }
  }
}
