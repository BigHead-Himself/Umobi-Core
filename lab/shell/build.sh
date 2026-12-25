#!/bin/bash
# lab/shell/build.sh [abi ...]   (default: armeabi-v7a x86_64) -> target/shell.apk
cd "$(dirname "$0")/../.."; rm -rf lab/shell/app/lib
for abi in "${@:-armeabi-v7a}"; do
  out=$(bash tools/cargo-android.sh "$abi" "$(pwd -W 2>/dev/null || pwd)/lab/shell" | tail -1) || exit 1
  mkdir -p "lab/shell/app/lib/$abi"; cp "$out/liblab_shell.so" "lab/shell/app/lib/$abi/"
done
bash tools/apk.sh lab/shell/app
