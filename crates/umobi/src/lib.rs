//! Mobicore: what every Umobi app has. The core of Umodo and its shell on one page, fingers instead of a mouse, Umokey instead
//! of a keyboard, and menus over the page. An app of its own is a small crate that says which apps are in it:
//!
//! ```ignore
//! umobi::app!(umobi::Which::only("calendar", "Umobi Calendar", "calendar/explore", || Box::new(umodo_calendar::Calendar::default())));
//! ```

pub mod device;
pub mod fingers;
pub mod menus;
pub mod phone;
pub mod quiet;
pub mod umokey;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "ios")]
pub mod apple;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub mod run;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub mod screen;

pub use phone::Phone;
use umodo_sdk::App;

/// What makes an app.
pub type Make = fn() -> Box<dyn App>;

/// The apps of one Umobi app.
pub struct Which {
    /// "calendar": its folder in the shared one, and the start of its links.
    pub name: &'static str,
    pub title: &'static str,
    pub apps: Vec<Make>,
    /// What it opens on at first, as "app/area".
    pub first: &'static str,
}

/// Apps of the core, by their names.
pub fn core_apps(names: &[&str]) -> Vec<Make> {
    umodo_apps::all().into_iter().filter(|m| names.contains(&m().manifest().name.as_str())).collect()
}

/// What even the smallest one has: the way to its areas and to other Umobi apps, files, a page and a canvas (both Idex's), and
/// settings.
pub const LEAST: &[&str] = &["launcher", "explorer", "idex", "settings"];

impl Which {
    /// Umobi Dev: what to start an app of one's own from.
    pub fn dev() -> Which {
        Which { name: "dev", title: "Umobi Dev", apps: core_apps(LEAST), first: "explorer/contents" }
    }

    /// One main app by itself.
    pub fn only(name: &'static str, title: &'static str, first: &'static str, make: Make) -> Which {
        let mut apps = core_apps(LEAST);
        apps.insert(0, make);
        Which { name, title, apps, first }
    }

    /// All apps of the core but Hotkeys, which Umokey is in place of, with main apps.
    pub fn whole(title: &'static str, main: Vec<Make>) -> Which {
        let mut apps: Vec<Make> = umodo_apps::all().into_iter().filter(|m| m().manifest().name != "hotkeys").collect();
        apps.extend(main);
        Which { name: "core", title, apps, first: "launcher" }
    }
}

/// Makes the library that the app's Java or Swift part loads.
#[macro_export]
macro_rules! app {
    ($which:expr) => {
        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        pub extern "system" fn JNI_OnLoad(vm: *mut $crate::android::JavaVM, _: *mut std::ffi::c_void) -> i32 {
            $crate::android::load(vm, || $which)
        }
        #[cfg(target_os = "ios")]
        #[unsafe(no_mangle)]
        pub extern "C" fn umobi_start(folder: *const std::ffi::c_char, own: *const std::ffi::c_char, wants: $crate::apple::Want) {
            $crate::apple::start(|| $which, folder, own, wants)
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        pub fn which() -> $crate::Which {
            $which
        }
    };
}
