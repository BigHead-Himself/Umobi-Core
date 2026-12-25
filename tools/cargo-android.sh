#!/bin/bash
# tools/cargo-android.sh <abi: armeabi-v7a | arm64-v8a | x86_64> <crate folder> [cargo options]
# Builds a crate for Android; prints the folder with the result. Output in target/cargo (or $CARGO_TARGET_DIR).
here=$(cd "$(dirname "$0")" && pwd -W 2>/dev/null || pwd); . "$here/env.sh"
abi=$1; crate=$2; shift 2
case $abi in armeabi-v7a) t=armv7-linux-androideabi c=armv7a-linux-androideabi ;; arm64-v8a) t=aarch64-linux-android c=$t ;; x86_64) t=x86_64-linux-android c=$t ;; *) echo "which abi?"; exit 1 ;; esac
export ANDROID_NDK=$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1); export ANDROID_NDK_HOME=$ANDROID_NDK
bin=$(ls -d "$ANDROID_NDK"/toolchains/llvm/prebuilt/*/bin); api=${MIN_SDK:-26}
x=""; [ -f "$bin/clang.exe" ] && x=.cmd
u=${t//-/_}; U=${u^^}
export CARGO_TARGET_${U}_LINKER="$bin/$c$api-clang$x" CC_$u="$bin/$c$api-clang$x" CXX_$u="$bin/$c$api-clang++$x" AR_$u="$bin/llvm-ar" LIBCLANG_PATH="$bin"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$here/../target/cargo}
cargo build --release --target "$t" --manifest-path "$crate/Cargo.toml" "$@" && echo "$CARGO_TARGET_DIR/$t/release"
