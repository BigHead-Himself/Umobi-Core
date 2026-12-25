# Umobi-Core

Umobi: Umodo's apps for phones and tablets. The parts that Umobi shares with the desktop (documents, menus, boxes, themes) stay in [Umodo-Core](https://github.com/BigHead-Himself/Umodo-Core); here goes what only a phone needs.

Nothing here is an app yet. `lab/` holds the tests that decide how the Alpha is built.

| Folder | What it answers | Results |
|---|---|---|
| `lab/tsb` | Umokey's one-hand modifier strip (⋅tsb): hold, tap, slide; which edge | [2026-12-25](lab/tsb/results/2026-12-25.md) |
| `lab/switch` | Going from one app to another without a visible switch, and one app showing another's live page | [2026-12-25](lab/switch/results/2026-12-25.md) |
| `lab/shell` | A page drawn by Rust with wgpu in a small Java shell: start, pictures a second, delay of touches, typing, coming back | [2026-12-25](lab/shell/results/2026-12-25.md) |
| `lab/skia` | Skia on Android, also on 32-bit phones: processor or graphics chip | [2026-12-25](lab/skia/results/2026-12-25.md) |
| `lab/wasm` | Apps as wasm modules: which engine, and whether they send triangles or descriptions | [2026-12-25](lab/wasm/results/2026-12-25.md) |
| `lab/keyboard` | Umokey: hotstrings, hotkeys and menus in other apps, by keyboard, overlay or accessibility service | [2026-12-25](lab/keyboard/results/2026-12-25.md) |
| `lab/folder` | One folder that all Umobi apps read and write | [2026-12-25](lab/folder/results/2026-12-25.md) |
| `lab/inject` | Several real fingers on a device from adb, for the tests above | |
| `tools` | An APK without Gradle (`apk.sh`), Rust for Android without cargo-ndk (`cargo-android.sh`), paths of the Android tools (`env.sh`, `adb.py`) | |

## Set up

Android SDK (platform 36 or newer, build-tools, platform-tools), the NDK (r30) and Rust with the targets `armv7-linux-androideabi`, `aarch64-linux-android`, `x86_64-linux-android` for the labs in Rust, a JDK 17 or newer, Node, Python with `av` and `numpy`. Set `ANDROID_HOME` and `JAVA_HOME`, or write them into `tools/local.env` (`NAME=value` lines; not in git).

```sh
bash tools/apk.sh lab/tsb/app                                    # -> target/tsb.apk
export EXTRA_JAVA=lab/switch/java; bash tools/apk.sh lab/switch/a; bash tools/apk.sh lab/switch/b
bash lab/inject/build.sh <serial>                                # the fingers, onto the device
bash lab/shell/build.sh armeabi-v7a x86_64                       # -> target/shell.apk
bash lab/keyboard/build.sh x86_64; python lab/keyboard/run.py <serial>   # changes the device's keyboard while it runs
bash tools/cargo-android.sh armeabi-v7a "$PWD/lab/wasm/host" --no-default-features   # lab-wasm, run through adb
```

The device tests only send fingers while the test app has the focus, and only record while it is on the screen: the device may be somebody's phone.
