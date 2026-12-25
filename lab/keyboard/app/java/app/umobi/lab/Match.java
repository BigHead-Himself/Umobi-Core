package app.umobi.lab;

/** The hotstrings, matched in Rust. */
final class Match {
  static { System.loadLibrary("lab_keyboard"); }
  static native byte[] typed(int c);
  static void log(String s) { android.util.Log.i("UMOBI", s); }
}
