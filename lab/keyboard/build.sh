#!/bin/bash
# lab/keyboard/build.sh [abi ...]   (default: armeabi-v7a) -> target/keyboard.apk
cd "$(dirname "$0")/../.."; rm -rf lab/keyboard/app/lib
for abi in "${@:-armeabi-v7a}"; do
  out=$(bash tools/cargo-android.sh "$abi" "$(pwd -W 2>/dev/null || pwd)/lab/keyboard" | tail -1) || exit 1
  mkdir -p "lab/keyboard/app/lib/$abi"; cp "$out/liblab_keyboard.so" "lab/keyboard/app/lib/$abi/"
done
bash tools/apk.sh lab/keyboard/app
