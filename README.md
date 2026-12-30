# Umobi-Core

Umobi: Umodo's apps for phones and tablets. The parts that Umobi shares with the desktop (documents, menus, boxes, themes) stay in [Umodo-Core](https://github.com/BigHead-Himself/Umodo-Core); here goes what only a phone needs.

## The apps

Eight apps come out of one crate. Each is Umodo itself on one page: the core and the shell run inside the app, a finger is the mouse, and Umokey is the keyboard.

| App | What is in it | Opens on |
|---|---|---|
| `core` (Umobi) | All apps of the core but Hotkeys, which Umokey is in place of, and all main apps | Launcher |
| `dev` (Umobi Dev) | The least that each of them has: Launcher, Explorer, Idex and Settings. What an app of one's own starts from | Explorer |
| `drawdoo`, `mindoo`, `tracker`, `calendar`, `training`, `mofoods` | One main app, with the Launcher, the Explorer, Idex and Settings beside it | That app |

| Folder | What is in it |
|---|---|
| `crates/umobi` | Everything that the apps share. `phone.rs` puts the page together and doesn't know which system it is on; `fingers.rs` makes clicks, drags, scrolling and right clicks out of touches; `umokey.rs` is the keyboard with its strip of modifiers; `menus.rs` shows menus over the page; `screen.rs` and `run.rs` draw it (wgpu); `android.rs` and `apple.rs` are the only parts that talk to a system; `quiet.rs` is a phone without a phone, for tests and pictures |
| `apps/*` | One small library for each app: only a line that says which apps are in it |
| `android` | The Java page (a surface, touches, the keyboard, the clipboard, notifications, files for other apps), the manifest and the icons |
| `ios` | The Swift page, the header of the Rust side, and the project for XcodeGen |
| `tools` | Building without Gradle: `umobi.sh` (an APK), `ios.sh` (an Xcode project), and what they use |

### Build and try them

Set up the tools as [below](#set-up). The core and the main apps come from their own repositories, pinned to a commit in `Cargo.toml`; the core and all main apps must be pinned to the same commit of the core.

```sh
bash tools/umobi.sh core arm64-v8a                    # -> target/umobi-core.apk; more than one ABI may follow
DEMO=1 bash tools/umobi.sh calendar arm64-v8a x86_64  # it fills an empty folder with made-up data, whose clock stands still
adb install -r target/umobi-calendar.apk
bash tools/ios.sh core                                # on a Mac: the library and ios/Umobi.xcodeproj
```

Without a phone:

```sh
cargo test -p umobi
cargo run -p umobi-core --example look -- <folder> launcher "explorer/contents;tap=Trip"   # pictures of its pages
```

### Where the data is

If the app may use all files, the main folder is `Umobi` in the phone's shared storage. All Umobi apps then have the same data, each tells the others about itself in `apps/<app>.json`, and the launcher shows them. What is only about one app (its session, its index) stays in that app's own folder, and each writes its history under its own device name, so no two apps write the same file. Without that permission an app has a folder of its own and works alone.

### State

- **Android**: 32-bit (Android 12) and 64-bit (Android 17) tried by hand, from Android 8 on by its manifest.
- **iOS**: the Rust part compiles, the Swift page has never been built or run.
- Links between the apps (`https://<app>.umobi.org/open/…`) go straight to the app, because the site that would confirm them isn't there yet. Synchronization isn't there either.
- Umokey only types into Umobi's own apps. As a keyboard for other apps it is still a test (`lab/keyboard`).

## The labs

`lab/` holds the tests that decided how the apps are built.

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

## Set up

Android SDK (platform 36 or newer, build-tools, platform-tools), the NDK (r30) and Rust with the targets `armv7-linux-androideabi`, `aarch64-linux-android`, `x86_64-linux-android` (and `aarch64-apple-ios` on a Mac), a JDK 17 or newer, Node, Python with `av` and `numpy`. Set `ANDROID_HOME` and `JAVA_HOME`, or write them into `tools/local.env` (`NAME=value` lines; not in git).

`KEYSTORE`, set the same way, is the file with the key that signs the APKs (password `android`). Without it, one is made in `target/`. A phone only takes an update that was signed with the key of the installed app, so it is better kept outside of the checkout.

The labs are built like this:

```sh
bash tools/apk.sh lab/tsb/app                                    # -> target/tsb.apk
export EXTRA_JAVA=lab/switch/java; bash tools/apk.sh lab/switch/a; bash tools/apk.sh lab/switch/b
bash lab/inject/build.sh <serial>                                # the fingers, onto the device
bash lab/shell/build.sh armeabi-v7a x86_64                       # -> target/shell.apk
bash lab/keyboard/build.sh x86_64; python lab/keyboard/run.py <serial>   # changes the device's keyboard while it runs
bash tools/cargo-android.sh armeabi-v7a "$PWD/lab/wasm/host" --no-default-features   # lab-wasm, run through adb
```

The device tests only send fingers while the test app has the focus, and only record while it is on the screen: the device may be somebody's phone.
