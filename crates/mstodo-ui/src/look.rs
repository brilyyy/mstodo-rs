//! How the window looks: layout by width, and the theme, font and unfocused translucency
//! from `ui.toml` (ADR-022).

use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::*;
use mstodo_core::ui_settings::{self, DARK, LIGHT, UiSettings};
use mstodo_core::{contrast, kitty};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Layout {
    /// Sidebar, task list and the detail pane side by side.
    Wide,
    /// Sidebar and one main column; the details replace the list.
    Medium,
    /// One column; the sidebar is a drawer from the title bar.
    Narrow,
}

/// Sidebar 260 + list 380 fit from 640; adding the 360 detail pane needs 1040.
pub fn layout(width: Pixels) -> Layout {
    match f32::from(width) {
        w if w >= 1040. => Layout::Wide,
        w if w >= 640. => Layout::Medium,
        _ => Layout::Narrow,
    }
}

/// The font when neither the settings nor the theme name one: the window is a developer UI.
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
#[cfg(windows)]
pub const MONO: &str = "Consolas";
// shortcut: assumes DejaVu (on most distros); GPUI falls back to another font when it is missing.
#[cfg(not(any(target_os = "macos", windows)))]
pub const MONO: &str = "DejaVu Sans Mono";

/// Theme-set JSON to register, each with where it came from (for the log).
pub struct ThemeSources {
    pub sets: Vec<(String, String)>,
    /// Number of kitty themes found; 0 means kitty or `kitten themes` never ran here.
    pub kitty: usize,
}

/// Blocking: the user's JSON themes first (they win a name clash), then every kitty theme.
/// Nothing is bundled: kitty's collection mixes licenses, this project is MIT (ADR-022).
pub fn theme_sources() -> ThemeSources {
    let mut sets = Vec::new();
    if let Some(dir) = ui_settings::themes_dir()
        && let Ok(entries) = std::fs::read_dir(&dir)
    {
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_some_and(|x| x == "json")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                sets.push((path.display().to_string(), text));
            }
        }
    }
    let themes = kitty::load_all();
    if let Some(json) = kitty::theme_set_json(&themes) {
        sets.push(("kitty themes".into(), json));
    }
    ThemeSources {
        sets,
        kitty: themes.len(),
    }
}

/// Themes the user can pick by name, with whether each is dark, sorted by name; the default
/// pair is offered as Light and Dark instead.
pub fn custom_themes(cx: &App) -> Vec<(SharedString, bool)> {
    let registry = ThemeRegistry::global(cx);
    let defaults = [
        registry.default_light_theme().name.clone(),
        registry.default_dark_theme().name.clone(),
    ];
    let mut themes: Vec<_> = registry
        .themes()
        .values()
        .filter(|t| !defaults.contains(&t.name))
        .map(|t| (t.name.clone(), t.mode.is_dark()))
        .collect();
    themes.sort_by_key(|(name, _)| name.to_lowercase());
    themes
}

pub(crate) fn rgb(color: Hsla) -> contrast::Rgb {
    let c = Rgba::from(color);
    [c.r, c.g, c.b]
}

/// `color` drawn over the opaque `base`, as the eye gets it.
pub(crate) fn over(color: Hsla, base: Hsla) -> contrast::Rgb {
    let (c, b, a) = (rgb(color), rgb(base), color.a);
    [0, 1, 2].map(|i| c[i] * a + b[i] * (1. - a))
}

pub(crate) fn hsla([r, g, b]: contrast::Rgb, a: f32) -> Hsla {
    Rgba { r, g, b, a }.into()
}

/// Apply the theme, font and the window opacity (1 is opaque).
pub fn apply(settings: &UiSettings, opacity: f32, window: &mut Window, cx: &mut App) {
    let registry = ThemeRegistry::global(cx);
    let (mut light, mut dark) = (
        registry.default_light_theme().clone(),
        registry.default_dark_theme().clone(),
    );
    let mode = match settings.theme.as_str() {
        LIGHT => ThemeMode::Light,
        DARK => ThemeMode::Dark,
        name => match registry.themes().get(name).cloned() {
            Some(custom) => {
                let mode = custom.mode;
                if mode.is_dark() {
                    dark = custom;
                } else {
                    light = custom;
                }
                mode
            }
            // "system", or a theme file that is gone.
            None => window.appearance().into(),
        },
    };
    let theme_font = if mode.is_dark() { &dark } else { &light }
        .font_family
        .clone();
    let theme = Theme::global_mut(cx);
    theme.light_theme = light;
    theme.dark_theme = dark;
    Theme::change(mode, None, cx);

    window.set_background_appearance(if opacity < 1. {
        WindowBackgroundAppearance::Transparent
    } else {
        WindowBackgroundAppearance::Opaque
    });
    Theme::update(cx, |theme| {
        theme.font_family = settings
            .font
            .clone()
            .map(SharedString::from)
            .or(theme_font)
            .unwrap_or_else(|| MONO.into());
        theme.font_size = px(settings.font_size);

        let c = &mut theme.colors;
        // Secondary text and errors must read 4.5:1 on every surface they sit on, whatever
        // the theme file says (the default light theme's meta text on a row is 3.8:1).
        let base = c.background;
        let surfaces: Vec<_> = [
            c.background,
            c.secondary,
            c.sidebar,
            c.list_hover,
            c.list_active,
            c.title_bar,
        ]
        .into_iter()
        .map(|c| over(c, base))
        .collect();
        let fg = rgb(c.foreground);
        for color in [&mut c.muted_foreground, &mut c.danger] {
            *color = hsla(contrast::readable(rgb(*color), fg, &surfaces, 4.5), 1.);
        }

        if opacity < 1. {
            // What is behind the window is unknown: secondary text matches the main text,
            // and text fades with the surfaces so it does not drown out the window behind.
            c.muted_foreground = c.foreground;
            for color in [
                &mut c.foreground,
                &mut c.muted_foreground,
                &mut c.sidebar_foreground,
                &mut c.secondary_foreground,
                &mut c.accent_foreground,
                &mut c.popover_foreground,
                &mut c.tab_foreground,
                &mut c.tab_active_foreground,
                &mut c.danger,
                &mut c.background,
                &mut c.sidebar,
                &mut c.title_bar,
                &mut c.secondary,
                &mut c.list_hover,
                &mut c.list_active,
                &mut c.accent,
                &mut c.input,
                &mut c.popover,
                &mut c.tab_bar,
            ] {
                *color = color.opacity(opacity);
            }
        }
    });
}

/// macOS: keep the window above the others (or back to normal). Main thread only.
#[cfg(target_os = "macos")]
pub fn set_always_on_top(window: &Window, on: bool) {
    use objc2_app_kit::{NSFloatingWindowLevel, NSNormalWindowLevel, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: GPUI hands out the window's live NSView, and we are on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    if let Some(w) = view.window() {
        w.setLevel(if on {
            NSFloatingWindowLevel
        } else {
            NSNormalWindowLevel
        });
    }
}

/// The opacity the window should have: full while focused, the setting while not.
pub fn target_opacity(settings: &UiSettings, focused: bool) -> f32 {
    if focused {
        1.
    } else {
        f32::from(settings.unfocused_opacity) / 100.
    }
}

/// Panels coming in (detail pane, drawer): short and decelerating. GPUI skips it when the
/// system asks for reduced motion.
pub fn slide() -> Animation {
    Animation::new(std::time::Duration::from_millis(180)).with_easing(ease_out_quint())
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's glob brings its own `test` attribute.
    use super::{Layout, layout};
    use gpui_kit::px;

    #[test]
    fn breakpoints() {
        assert_eq!(layout(px(360.)), Layout::Narrow);
        assert_eq!(layout(px(639.)), Layout::Narrow);
        assert_eq!(layout(px(640.)), Layout::Medium);
        assert_eq!(layout(px(1039.)), Layout::Medium);
        assert_eq!(layout(px(1040.)), Layout::Wide);
        assert_eq!(layout(px(2560.)), Layout::Wide);
    }

    fn registered(json: &str) -> Vec<(String, bool)> {
        let set: gpui_kit::component::ThemeSet = serde_json::from_str(json).unwrap();
        set.themes
            .iter()
            .map(|t| (t.name.to_string(), t.mode.is_dark()))
            .collect()
    }

    #[test]
    fn kitty_themes_parse_as_theme_sets() {
        let conf = "## name: Paper\nforeground #1c1c1c\nbackground #f2eede\ncolor4 #1e6fcc\n";
        let theme = mstodo_core::kitty::parse_conf(conf, "paper");
        let json = mstodo_core::kitty::theme_set_json(&[theme]).unwrap();
        assert_eq!(registered(&json), [("Paper".to_string(), false)]);
    }

    /// Every theme of this machine's `kitten themes` cache: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn local_kitty_cache_parses() {
        let themes = mstodo_core::kitty::load_all();
        let json = mstodo_core::kitty::theme_set_json(&themes).expect("run `kitten themes` once");
        assert_eq!(registered(&json).len(), themes.len());
        let set: gpui_kit::component::ThemeSet = serde_json::from_str(&json).unwrap();
        for config in set.themes {
            let mut theme = gpui_kit::component::Theme::default();
            theme.apply_config(&std::rc::Rc::new(config));
        }
    }
}

/// A name as the developer look shows it: lowercase, words joined by `-` ("My Day" → "my-day").
pub fn slug(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod slug_tests {
    #[test]
    fn slug_lowercases_and_joins_words() {
        assert_eq!(super::slug("Assigned to Me"), "assigned-to-me");
        assert_eq!(super::slug("  DBS "), "dbs");
        assert_eq!(super::slug("mstodo-rs"), "mstodo-rs");
    }
}
