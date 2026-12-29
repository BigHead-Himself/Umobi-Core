#!/bin/bash
# tools/umobi.sh <app: core, dev, calendar…> <abi: armeabi-v7a, arm64-v8a, x86_64>… -> target/umobi-<app>.apk
# DEMO=1: it fills an empty folder with made-up data, whose clock stands still. CARGO_ARGS: more words for cargo.
set -e
cd "$(dirname "$0")/.."; top=$(pwd -W 2>/dev/null || pwd); app=$1; shift
title=$(sed -n 's/^title = "\(.*\)"$/\1/p' "apps/$app/Cargo.toml")
b="target/app/$app"; rm -rf "$b"; mkdir -p "$b"
for abi in "${@:-arm64-v8a}"; do
  out=$(bash tools/cargo-android.sh "$abi" "$top/apps/$app" ${CARGO_ARGS:-} ${DEMO:+--features demo} | tail -1)
  mkdir -p "$b/lib/$abi"; cp "$out/libumobi_$app.so" "$b/lib/$abi/libumobi.so"
done
cp -r android/java android/res "$b/"; mkdir -p "$b/res/mipmap-xxhdpi"; cp "android/icons/$app.png" "$b/res/mipmap-xxhdpi/icon.png"
sed "s/@PACKAGE@/app.umobi.$app/; s/@PACKAGE@/app.umobi.$app/; s/@TITLE@/$title/; s/@NAME@/$app/; s/@DEBUG@/$([ -n "$DEMO" ] && echo true || echo false)/" android/AndroidManifest.xml > "$b/AndroidManifest.xml"
MIN_SDK=26 bash tools/apk.sh "$b" "$top/target/umobi-$app.apk"
