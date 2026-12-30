#!/bin/bash
# tools/ios.sh <app: core, dev, calendar…>: builds the Rust library for iPhones and makes the Xcode project (needs a Mac with Xcode
# and XcodeGen). Not tried on a device yet.
set -e
cd "$(dirname "$0")/.."; export UMOBI_APP=$1
export UMOBI_TITLE=$(sed -n 's/^title = "\(.*\)"$/\1/p' "apps/$1/Cargo.toml") UMOBI_LIB="$PWD/target/aarch64-apple-ios/release"
cargo rustc -p "umobi-$1" --lib --crate-type staticlib --release --target aarch64-apple-ios
cd ios && xcodegen && echo "ios/Umobi.xcodeproj is there: choose a team in it, and run it"
