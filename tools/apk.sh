#!/bin/bash
# tools/apk.sh <app folder> [out.apk]
# Makes an APK without Gradle: AndroidManifest.xml, java/, and if there are any res/, assets/, lib/<abi>/*.so.
# A file "assets.txt" in the folder lists more files to put into assets/ (paths from the repo's top).
set -e
here=$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd); . "$here/env.sh"; top="$here/.."
app=$(cd "$1" && pwd -W 2>/dev/null || pwd); name=$(basename "$app"); [ "$name" = app ] && name=$(basename "$(dirname "$app")"); b="$top/target/apk/$name"; out=${2:-$top/target/$name.apk}
rm -rf "$b"; mkdir -p "$b/classes" "$b/zip" "$b/assets"
[ -d "$app/assets" ] && cp -r "$app/assets/." "$b/assets/"
if [ -f "$app/assets.txt" ]; then while read -r f to; do f=${f%$'\r'}; [ -z "$f" ] || { mkdir -p "$b/assets/$(dirname "${to:-$f}")"; cp "$top/$f" "$b/assets/${to:-$f}"; }; done < "$app/assets.txt"; fi
res=(); if [ -d "$app/res" ]; then "$BT/aapt2" compile --dir "$app/res" -o "$b/res.zip"; res=("$b/res.zip"); fi
"$BT/aapt2" link -I "$JAR" --manifest "$app/AndroidManifest.xml" -A "$b/assets" --java "$b/gen" --auto-add-overlay \
  --min-sdk-version "${MIN_SDK:-26}" --target-sdk-version "${TARGET_SDK:-36}" -o "$b/base.apk" "${res[@]}"
src=$(find "$app/java" ${EXTRA_JAVA:-} "$b/gen" -name '*.java' 2>/dev/null || true)
if [ -n "$src" ]; then
  "$JAVA_HOME/bin/javac" -nowarn --release 17 -cp "$JAR" -d "$b/classes" $src 2>&1 | grep -v '^Note:' || true
  d8 --min-api "${MIN_SDK:-26}" --lib "$JAR" --output "$b/zip" $(find "$b/classes" -name '*.class')
fi
[ -d "$app/lib" ] && cp -r "$app/lib" "$b/zip/lib"
cp "$b/base.apk" "$b/unaligned.apk"
python - "$b/unaligned.apk" "$b/zip" <<'PY'
import os, sys, zipfile
z = zipfile.ZipFile(sys.argv[1], 'a')
for d, _, fs in os.walk(sys.argv[2]):
    for f in fs:
        p = os.path.join(d, f); a = os.path.relpath(p, sys.argv[2]).replace(os.sep, '/')
        z.write(p, a, zipfile.ZIP_STORED if a.endswith('.so') else zipfile.ZIP_DEFLATED)   # .so: read straight from the APK
z.close()
PY
"$BT/zipalign" -f -P 16 4 "$b/unaligned.apk" "$b/aligned.apk"
ks="${KEYSTORE:-$top/target/debug.keystore}"
[ -f "$ks" ] || "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$ks" -storepass android -keypass android -alias debug -dname "CN=Umobi Debug" -keyalg RSA -keysize 2048 -validity 10000 2>/dev/null
apksigner sign --ks "$ks" --ks-pass pass:android --out "$out" "$b/aligned.apk"; rm -f "$out.idsig"
echo "$out: $(stat -c %s "$out") bytes"
