//! The default icon bundle, plus the icons it lacks: `List` (the bundle has no list icon, and the
//! menu icon in its place reads as a hamburger button on every custom list).

use gpui_kit::{AssetSource, SharedString};

gpui_kit::assets::icon_assets!(ExtraIcons, [List]);

/// The app icon (512 px): the Dock icon of release builds on macOS, the packaged icon on Linux.
pub const APP_ICON: &[u8] = include_bytes!("../assets/mstodo.png");

/// The About dialog's logo: the app icon in release builds, the author's v0idfunc logo in debug
/// builds (so a dev build is told apart at a glance).
pub const LOGO: &str = "logo.png";
const LOGO_BYTES: &[u8] = if cfg!(debug_assertions) {
    include_bytes!("../assets/v0idfunc.png")
} else {
    APP_ICON
};

/// The app icon on a transparent margin (80% of the canvas): Apple's icon grid. Without it the
/// Dock shows it larger than every other app.
#[cfg(target_os = "macos")]
const DOCK_ICON: &[u8] = include_bytes!("../assets/mstodo-dock.png");

/// macOS: show the app icon in the Dock and the app switcher. Main thread only.
#[cfg(target_os = "macos")]
#[cfg_attr(debug_assertions, allow(dead_code))] // called by release builds only
pub fn set_dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(DOCK_ICON);
    match NSImage::initWithData(NSImage::alloc(), &data) {
        // SAFETY: on the main thread (checked above), with a valid image.
        Some(image) => unsafe {
            NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image))
        },
        None => log::warn!("app icon: not an image"),
    }
}

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(LOGO_BYTES.into()));
        }
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
