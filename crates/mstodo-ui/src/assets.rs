//! The default icon bundle, plus the icons it lacks: `List` (the bundle has no list icon, and the
//! menu icon in its place reads as a hamburger button on every custom list).

use gpui_kit::assets::IconName;
use gpui_kit::{AssetSource, SharedString};

gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        Pin,
        PinOff,
        List,
        Briefcase,
        House,
        Book,
        Folder,
        Code,
        Terminal,
        Server,
        Bug,
        Wrench,
        Rocket,
        Lightbulb,
        Target,
        Flag,
        Heart,
        ShoppingCart,
        Wallet,
        Gift,
        Coffee,
        Dumbbell,
        GraduationCap,
        Plane,
        Music,
        Gamepad2,
        Users,
        Leaf
    ]
);

/// Icons a custom list can wear (right-click a list → Icon), by the name `ui.toml` keeps.
pub const LIST_ICONS: [(&str, IconName); 26] = [
    ("list", IconName::List),
    ("briefcase", IconName::Briefcase),
    ("house", IconName::House),
    ("book", IconName::Book),
    ("folder", IconName::Folder),
    ("code", IconName::Code),
    ("terminal", IconName::Terminal),
    ("server", IconName::Server),
    ("bug", IconName::Bug),
    ("wrench", IconName::Wrench),
    ("rocket", IconName::Rocket),
    ("lightbulb", IconName::Lightbulb),
    ("target", IconName::Target),
    ("flag", IconName::Flag),
    ("heart", IconName::Heart),
    ("shopping-cart", IconName::ShoppingCart),
    ("wallet", IconName::Wallet),
    ("gift", IconName::Gift),
    ("coffee", IconName::Coffee),
    ("dumbbell", IconName::Dumbbell),
    ("graduation-cap", IconName::GraduationCap),
    ("plane", IconName::Plane),
    ("music", IconName::Music),
    ("gamepad", IconName::Gamepad2),
    ("users", IconName::Users),
    ("leaf", IconName::Leaf),
];

/// A list's icon from its saved name; the plain list icon when unset or unknown.
pub fn list_icon(name: Option<&str>) -> IconName {
    LIST_ICONS
        .iter()
        .find(|(n, _)| Some(*n) == name)
        .map_or(IconName::List, |(_, icon)| *icon)
}

/// The app icon (512 px): the Dock icon of release builds on macOS, the packaged icon on Linux.
pub const APP_ICON: &[u8] = include_bytes!("../assets/mstodo.png");

/// The About dialog's logo: the app icon.
pub const LOGO: &str = "logo.png";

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
            return Ok(Some(APP_ICON.into()));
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
