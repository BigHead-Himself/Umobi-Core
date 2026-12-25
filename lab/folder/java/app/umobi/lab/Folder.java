package app.umobi.lab;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.UriPermission;
import android.database.ContentObserver;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.FileObserver;
import android.os.Handler;
import android.os.Looper;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Locale;

/** The folder that Umobi apps share: chosen by the person once in each app, or reached by its path with "all files access".
 *  am start -n app.umobi.lab.folder.a/app.umobi.lab.Folder --es do pick|granted|fill|measure|direct|note|watch|clean [--ei n 500] [--es text ...] */
public class Folder extends Activity {
  static final String PATH = "/storage/emulated/0/Documents/UmobiTest", ID = "primary:Documents/UmobiTest";
  static void log(String s) { android.util.Log.i("UMOBI", s); }
  static double ms(long t) { return (System.nanoTime() - t) / 1e6; }
  ContentResolver r; Uri tree;
  @Override protected void onCreate(Bundle b) { super.onCreate(b); r = getContentResolver(); act(getIntent()); }
  @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); act(i); }

  void act(Intent in) {
    String what = in.getStringExtra("do"); int n = in.getIntExtra("n", 500); if (what == null) return; String text = in.getStringExtra("text"); log(getPackageName().replaceAll(".*\\.", "") + ": " + what); tree = null;
    if (what.equals("pick")) {
      Intent p = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE); p.putExtra(DocumentsContract.EXTRA_INITIAL_URI, DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", ID)); startActivityForResult(p, 1); return;
    }
    for (UriPermission p : r.getPersistedUriPermissions()) if (p.getUri().toString().endsWith("UmobiTest")) tree = p.getUri();
    if (what.equals("granted")) { log("kept permission: " + tree); return; }
    new Thread(() -> { try { work(what, n, text); } catch (Throwable e) { log("failed: " + e); } }).start();
  }
  @Override protected void onActivityResult(int q, int ok, Intent d) {
    super.onActivityResult(q, ok, d); if (d == null) { log("nothing picked"); return; } r.takePersistableUriPermission(d.getData(), 3); log("picked " + d.getData());
  }

  static class Item { String id, name; long changed; }
  Uri root() { return DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree)); }
  ArrayList<Item> list() {
    ArrayList<Item> l = new ArrayList<>(); Uri u = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
    try (Cursor c = r.query(u, new String[]{Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_LAST_MODIFIED}, null, null, null)) { while (c.moveToNext()) { Item i = new Item(); i.id = c.getString(0); i.name = c.getString(1); i.changed = c.getLong(2); l.add(i); } } return l;
  }
  byte[] read(String id) throws Exception { try (InputStream s = r.openInputStream(DocumentsContract.buildDocumentUriUsingTree(tree, id))) { return s.readAllBytes(); } }
  void write(Uri u, byte[] b) throws Exception { try (OutputStream s = r.openOutputStream(u, "wt")) { s.write(b); } }
  static byte[] body(int i) { StringBuilder s = new StringBuilder("{\"umodo\":\"boxy/1\",\"name\":\"box " + i + "\",\"text\":\""); while (s.length() < 2000) s.append("line of text "); return s.append("\"}").toString().getBytes(StandardCharsets.UTF_8); }
  static String median(ArrayList<Double> v) { Collections.sort(v); return String.format(Locale.ROOT, "%.2f ms median, %.2f at 95 of 100", v.get(v.size() / 2), v.get(v.size() * 95 / 100)); }

  void work(String what, int n, String text) throws Exception {
    long t = System.nanoTime(); ArrayList<Double> v = new ArrayList<>(); File dir = new File(PATH);
    switch (what) {
      case "fill": { dir.mkdirs(); for (int i = 0; i < n; i++) Files.write(new File(dir, "box-" + i + ".boxy").toPath(), body(i)); log(String.format(Locale.ROOT, "by path: wrote %d files of 2 KB in %.0f ms", n, ms(t))); break; }
      case "direct": {
        File[] l = dir.listFiles(); long k = 0; for (File f : l) k += f.lastModified(); log(String.format(Locale.ROOT, "by path: listed %d with their times in %.1f ms", l.length, ms(t)));
        for (int i = 0; i < Math.min(200, l.length); i++) { long q = System.nanoTime(); Files.readAllBytes(l[i].toPath()); v.add(ms(q)); } log("by path: read a file in " + median(v)); v.clear();
        for (int i = 0; i < 50; i++) { long q = System.nanoTime(); Files.write(new File(dir, "box-" + i + ".boxy").toPath(), body(i)); v.add(ms(q)); } log("by path: wrote a file in " + median(v)); break;
      }
      case "measure": {
        for (int i = 0; i < 5; i++) { long q = System.nanoTime(); int c = list().size(); log(String.format(Locale.ROOT, "picked folder: listed %d with their times in %.1f ms", c, ms(q))); }
        ArrayList<Item> l = list(); for (int i = 0; i < Math.min(200, l.size()); i++) { long q = System.nanoTime(); read(l.get(i).id); v.add(ms(q)); } log("picked folder: read a file in " + median(v)); v.clear();
        for (int i = 0; i < Math.min(50, l.size()); i++) { long q = System.nanoTime(); write(DocumentsContract.buildDocumentUriUsingTree(tree, l.get(i).id), body(i)); v.add(ms(q)); } log("picked folder: wrote a file in " + median(v)); v.clear();
        for (int i = 0; i < 20; i++) { long q = System.nanoTime(); Uri u = DocumentsContract.createDocument(r, root(), "application/octet-stream", "new-" + i + ".boxy"); write(u, body(i)); v.add(ms(q)); DocumentsContract.deleteDocument(r, u); } log("picked folder: made a new file in " + median(v)); break;
      }
      case "note": { Uri u = null; for (Item i : list()) if (i.name.equals("theme.ulook")) u = DocumentsContract.buildDocumentUriUsingTree(tree, i.id); if (u == null) u = DocumentsContract.createDocument(r, root(), "application/octet-stream", "theme.ulook"); write(u, text.getBytes(StandardCharsets.UTF_8)); log("wrote \"" + text + "\" at " + System.currentTimeMillis()); break; }
      case "watch": {
        Handler h = new Handler(Looper.getMainLooper()); Uri u = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
        Cursor keep = r.query(u, new String[]{Document.COLUMN_DOCUMENT_ID}, null, null, null);   // the provider only reports a folder that somebody has listed and holds on to
        keep.registerContentObserver(new ContentObserver(h) { @Override public void onChange(boolean s) { log("told of a change at " + System.currentTimeMillis()); new Thread(() -> { try { for (Item i : list()) if (i.name.equals("theme.ulook")) log("theme.ulook now says \"" + new String(read(i.id)) + "\" at " + System.currentTimeMillis()); } catch (Exception e) { log("failed: " + e); } }).start(); } });
        watcher = new FileObserver(dir, FileObserver.CLOSE_WRITE | FileObserver.CREATE) { @Override public void onEvent(int e, String p) { log("file watcher: " + p + " at " + System.currentTimeMillis()); } }; watcher.startWatching(); held = keep; log("watching"); break;
      }
      case "clean": { File[] l = dir.listFiles(); if (l != null) for (File f : l) f.delete(); log("removed the test folder: " + dir.delete()); if (tree != null) r.releasePersistableUriPermission(tree, 3); break; }
    }
  }
  FileObserver watcher; Cursor held;
}
