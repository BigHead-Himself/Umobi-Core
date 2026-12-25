"""Where adb is: ANDROID_HOME, or tools/local.env (NAME=value lines, not in git)."""
import os, pathlib
_f = pathlib.Path(__file__).with_name('local.env')
_local = dict(l.strip().split('=', 1) for l in _f.read_text().splitlines() if '=' in l) if _f.exists() else {}
SDK = os.environ.get('ANDROID_HOME') or _local.get('ANDROID_HOME') or exit('Set ANDROID_HOME, or write it into tools/local.env')
ADB = SDK + '/platform-tools/adb'
