//! kitty terminal themes (the `kitten themes` collection) as UI themes.
//!
//! Read at runtime from the user's own kitty data, never bundled: the collection mixes licenses
//! (GPL-3.0 for the repo, per-theme MIT/GPL/CC/...), while this project is MIT. `kitten themes`
//! keeps the whole collection in `~/.cache/kitty/kitty-themes.zip`; custom ones live in
//! `~/.config/kitty/themes/*.conf`. Without kitty's zip, the same collection is downloaded once
//! from the URL `kitten themes` uses, into `~/.cache/mstodo-rs/kitty-themes.zip`.
//!
//! The output is gpui-component's theme-set JSON (`{"name", "themes": [{"name", "mode", "colors"}]}`),
//! for `ThemeRegistry::load_themes_from_str`. Every surface color is filled from the terminal palette,
//! since a key left out falls back to gpui-component's gray default and would clash.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One kitty theme file: its `## name:` style metadata and its color settings.
#[derive(Debug, Clone, PartialEq)]
pub struct KittyTheme {
    pub name: String,
    pub author: Option<String>,
    pub license: Option<String>,
    pub colors: BTreeMap<String, String>,
}

/// Parse a kitty `.conf` theme. `fallback_name` is used when the file has no `## name:` line.
pub fn parse_conf(text: &str, fallback_name: &str) -> KittyTheme {
    let mut theme = KittyTheme {
        name: fallback_name.to_string(),
        author: None,
        license: None,
        colors: BTreeMap::new(),
    };
    for line in text.lines().map(str::trim) {
        if let Some(meta) = line.strip_prefix("##") {
            if let Some((key, value)) = meta.split_once(':') {
                let value = value.trim().to_string();
                match key.trim().to_ascii_lowercase().as_str() {
                    "name" if !value.is_empty() => theme.name = value,
                    "author" => theme.author = Some(value),
                    "license" => theme.license = Some(value),
                    _ => {}
                }
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(key), Some(value)) = (parts.next(), parts.next())
            && parse_hex(value).is_some()
        {
            theme
                .colors
                .insert(key.to_string(), value.to_ascii_lowercase());
        }
    }
    theme
}

type Rgb = [f32; 3];

fn parse_hex(value: &str) -> Option<Rgb> {
    let hex = value.strip_prefix('#')?;
    let hex = match hex.len() {
        6 => hex.to_string(),
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        _ => return None,
    };
    let byte = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|b| b as f32 / 255.0)
    };
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn hex(c: Rgb) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c[0]), byte(c[1]), byte(c[2]))
}

/// `a` moved toward `b` by `t` (0 = a, 1 = b).
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// WCAG relative luminance.
fn luminance(c: Rgb) -> f32 {
    let lin = |v: f32| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG contrast ratio, 1..=21.
fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Whichever of `bg` / `fg` reads better on `color`.
fn on(color: Rgb, bg: Rgb, fg: Rgb) -> Rgb {
    if contrast(color, bg) >= contrast(color, fg) {
        bg
    } else {
        fg
    }
}

// kitty's built-in palette, for themes that leave a color out.
const KITTY_DEFAULTS: [&str; 16] = [
    "#000000", "#cc0403", "#19cb00", "#cecb00", "#0d73cc", "#cb1ed1", "#0dcdcd", "#dddddd",
    "#767676", "#f2201f", "#23fd00", "#fffd00", "#1a8fff", "#fd28ff", "#14ffff", "#ffffff",
];

/// The theme as one gpui-component `ThemeConfig` JSON object.
pub fn to_theme_config(theme: &KittyTheme) -> Value {
    let get = |key: &str| theme.colors.get(key).and_then(|v| parse_hex(v));
    let bg = get("background").unwrap_or([0.0; 3]);
    let fg = get("foreground").unwrap_or([0.87; 3]);
    let ansi: Vec<Rgb> = (0..16)
        .map(|i| {
            get(&format!("color{i}"))
                .or_else(|| parse_hex(KITTY_DEFAULTS[i]))
                .unwrap()
        })
        .collect();
    let dark = luminance(bg) < luminance(fg);
    // The accent: the first of blue, bright blue, cyan, magenta that stands out from the
    // background; the foreground if none does (some palettes are near monochrome).
    let primary = [ansi[4], ansi[12], ansi[6], ansi[5]]
        .into_iter()
        .find(|c| contrast(*c, bg) >= 3.0)
        .unwrap_or(fg);
    let surface = |t: f32| hex(mix(bg, fg, t));
    let tint = |c: Rgb, t: f32| hex(mix(bg, c, t));
    let state = |c: Rgb| {
        (
            hex(c),
            hex(on(c, bg, fg)),
            hex(mix(c, fg, 0.12)),
            hex(mix(c, bg, 0.15)),
        )
    };
    let selection = get("selection_background").unwrap_or(mix(bg, primary, 0.35));
    let cursor = get("cursor").unwrap_or(fg);
    let link = get("url_color")
        .filter(|c| contrast(*c, bg) >= 3.0)
        .unwrap_or(primary);
    let border = surface(0.16);
    // Secondary text sits on the page, on rows (also hovered) and on the selected row: 4.5:1 on all.
    let muted_fg = hex(crate::contrast::readable(
        mix(fg, bg, 0.38),
        fg,
        &[bg, mix(bg, fg, 0.11), mix(bg, primary, 0.2)],
        4.5,
    ));

    let mut colors = Map::new();
    let mut set = |key: &str, value: String| {
        colors.insert(key.to_string(), Value::String(value));
    };
    set("background", hex(bg));
    set("foreground", hex(fg));
    set("border", border.clone());
    set("input.border", surface(0.22));
    set("ring", hex(primary));
    set("caret", hex(cursor));
    set("selection.background", hex(selection));
    set("link", hex(link));
    set("link.hover", hex(mix(link, fg, 0.25)));
    set("link.active", hex(mix(link, bg, 0.2)));
    set("muted.background", surface(0.08));
    set("muted.foreground", muted_fg.clone());
    set("accent.background", surface(0.11));
    set("accent.foreground", hex(fg));
    set("secondary.background", surface(0.07));
    set("secondary.hover.background", surface(0.12));
    set("secondary.active.background", surface(0.16));
    set("secondary.foreground", hex(fg));
    for (name, color) in [
        ("primary", primary),
        ("danger", ansi[1]),
        ("success", ansi[2]),
        ("warning", ansi[3]),
        ("info", ansi[4]),
    ] {
        let (base, text, hover, active) = state(color);
        set(&format!("{name}.background"), base);
        set(&format!("{name}.foreground"), text);
        set(&format!("{name}.hover.background"), hover);
        set(&format!("{name}.active.background"), active);
    }
    set("popover.background", surface(0.05));
    set("popover.foreground", hex(fg));
    set("overlay", format!("{}99", hex(mix(bg, [0.0; 3], 0.5))));
    set("window.border", border.clone());
    set("title_bar.background", surface(0.04));
    set("title_bar.border", border.clone());
    set("status_bar.background", surface(0.04));
    set("status_bar.border", border.clone());
    set("sidebar.background", surface(0.04));
    set("sidebar.foreground", hex(fg));
    set("sidebar.border", border.clone());
    set("sidebar.accent.background", surface(0.11));
    set("sidebar.accent.foreground", hex(fg));
    set("sidebar.primary.background", hex(primary));
    set("sidebar.primary.foreground", hex(on(primary, bg, fg)));
    set("list.background", hex(bg));
    set("list.even.background", surface(0.025));
    set("list.head.background", surface(0.05));
    set("list.hover.background", surface(0.07));
    set("list.active.background", tint(primary, 0.2));
    set("list.active.border", hex(primary));
    set("list.highlight.foreground", hex(primary));
    set("table.background", hex(bg));
    set("table.even.background", surface(0.025));
    set("table.head.background", surface(0.05));
    set("table.head.foreground", muted_fg.clone());
    set("table.hover.background", surface(0.07));
    set("table.active.background", tint(primary, 0.2));
    set("table.active.border", hex(primary));
    set("table.row.border", surface(0.1));
    set("tab_bar.background", surface(0.04));
    set("tab_bar.segmented.background", surface(0.08));
    set("tab.background", surface(0.04));
    set("tab.foreground", muted_fg);
    set("tab.active.background", hex(bg));
    set("tab.active.foreground", hex(fg));
    set("scrollbar.background", format!("{}00", hex(bg)));
    set("scrollbar.thumb.background", surface(0.24));
    set("scrollbar.thumb.hover.background", surface(0.34));
    set("switch.background", surface(0.2));
    set("switch.thumb.background", hex(if dark { fg } else { bg }));
    set("slider.background", hex(primary));
    set("slider.thumb.background", hex(fg));
    set("progress.bar.background", hex(primary));
    set("skeleton.background", surface(0.08));
    set("accordion.background", hex(bg));
    set("drop_target.background", tint(primary, 0.15));
    set("drag.border", hex(primary));
    for (name, normal, bright) in [
        ("red", 1, 9),
        ("green", 2, 10),
        ("yellow", 3, 11),
        ("blue", 4, 12),
        ("magenta", 5, 13),
        ("cyan", 6, 14),
    ] {
        set(&format!("base.{name}"), hex(ansi[normal]));
        set(&format!("base.{name}.light"), hex(ansi[bright]));
    }
    for (i, idx) in [4, 2, 3, 5, 6].into_iter().enumerate() {
        set(&format!("chart.{}", i + 1), hex(ansi[idx]));
    }
    json!({
        "name": theme.name,
        "mode": if dark { "dark" } else { "light" },
        "colors": Value::Object(colors),
    })
}

/// Every theme from kitty's cache zip and its custom themes dir, as one theme-set JSON string.
/// `None` when neither has any theme (kitty absent, `kitten themes` never run).
pub fn theme_set_json(themes: &[KittyTheme]) -> Option<String> {
    if themes.is_empty() {
        return None;
    }
    let set = json!({
        "name": "kitty themes",
        "url": "https://github.com/kovidgoyal/kitty-themes",
        "themes": themes.iter().map(to_theme_config).collect::<Vec<_>>(),
    });
    Some(set.to_string())
}

/// The collection `kitten themes` downloads.
const COLLECTION_URL: &str = "https://codeload.github.com/kovidgoyal/kitty-themes/zip/master";

fn env_dir(var: &str, fallback: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))
}

/// `~/.cache/kitty/kitty-themes.zip` (written by `kitten themes`) and `~/.config/kitty/themes`.
pub fn default_sources() -> (Option<PathBuf>, Option<PathBuf>) {
    (
        env_dir("XDG_CACHE_HOME", ".cache").map(|d| d.join("kitty").join("kitty-themes.zip")),
        env_dir("XDG_CONFIG_HOME", ".config").map(|d| d.join("kitty").join("themes")),
    )
}

/// Our own copy of the collection, downloaded when kitty's is missing. Blocking: call it off the
/// UI thread. `None` when it is not there and the download failed (offline): no kitty themes.
// shortcut: downloaded once and never refreshed; delete the file to get new themes.
fn downloaded_collection() -> Option<PathBuf> {
    let path = env_dir("XDG_CACHE_HOME", ".cache")?
        .join("mstodo-rs")
        .join("kitty-themes.zip");
    if path.exists() {
        return Some(path);
    }
    log::info!("downloading kitty's theme collection");
    match download(COLLECTION_URL, &path) {
        Ok(()) => Some(path),
        Err(e) => {
            log::warn!("kitty themes download: {e}");
            None
        }
    }
}

fn download(url: &str, to: &Path) -> std::io::Result<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = to.with_extension("zip.part");
    let response = ureq::get(url).call().map_err(std::io::Error::other)?;
    std::io::copy(
        &mut response.into_body().into_reader(),
        &mut std::fs::File::create(&part)?,
    )?;
    keep_if_zip(&part, to)
}

/// Move `part` to `to` only if it is a readable zip: a cut-off download or an error page must
/// not become the cache, which would never be fetched again.
fn keep_if_zip(part: &Path, to: &Path) -> std::io::Result<()> {
    if let Err(e) = zip::ZipArchive::new(std::fs::File::open(part)?) {
        let _ = std::fs::remove_file(part);
        return Err(std::io::Error::other(format!("not a zip: {e}")));
    }
    std::fs::rename(part, to)
}

fn stem(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".conf").unwrap_or(file).to_string()
}

/// Themes from the `kitten themes` zip. Errors are logged; a bad entry is skipped.
pub fn load_zip(path: &Path) -> Vec<KittyTheme> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return Vec::new(),
    };
    let mut archive = match zip::ZipArchive::new(file) {
        Ok(archive) => archive,
        Err(e) => {
            log::warn!("kitty themes zip unreadable: {e}");
            return Vec::new();
        }
    };
    let mut themes = Vec::new();
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let Ok(name) = entry.name().map(|n| n.to_string()) else {
            continue;
        };
        if !name.ends_with(".conf") || !name.contains("/themes/") {
            continue;
        }
        let mut text = String::new();
        if entry.read_to_string(&mut text).is_ok() {
            themes.push(parse_conf(&text, &stem(&name)));
        }
    }
    themes
}

/// Themes from a directory of `.conf` files.
pub fn load_dir(dir: &Path) -> Vec<KittyTheme> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "conf"))
        .filter_map(|e| {
            let text = std::fs::read_to_string(e.path()).ok()?;
            Some(parse_conf(&text, &stem(&e.path().to_string_lossy())))
        })
        .collect()
}

/// All kitty themes (this machine's, else the downloaded collection), custom ones winning over same-named collection ones, by name.
pub fn load_all() -> Vec<KittyTheme> {
    let (zip, dir) = default_sources();
    let zip = zip.filter(|p| p.exists()).or_else(downloaded_collection);
    let mut by_name = BTreeMap::new();
    for theme in zip.as_deref().map(load_zip).unwrap_or_default() {
        by_name.insert(theme.name.clone(), theme);
    }
    for theme in dir.as_deref().map(load_dir).unwrap_or_default() {
        by_name.insert(theme.name.clone(), theme);
    }
    by_name.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRACULA: &str = "# vim:ft=kitty\n## name: Dracula\n## author: Keegan Carruthers-Smith\n## license: MIT\n\nforeground            #f8f8f2\nbackground            #282a36\nselection_background  #44475a\nurl_color #8be9fd\ncolor0  #21222c\ncolor1  #ff5555\ncolor2  #50fa7b\ncolor3  #f1fa8c\ncolor4  #bd93f9\ncolor12 #d6acff\ncursor #f8f8f2\nactive_tab_font_style bold\n";

    #[test]
    fn parses_metadata_and_colors() {
        let t = parse_conf(DRACULA, "fallback");
        assert_eq!(t.name, "Dracula");
        assert_eq!(t.license.as_deref(), Some("MIT"));
        assert_eq!(t.colors["background"], "#282a36");
        assert!(
            !t.colors.contains_key("active_tab_font_style"),
            "non-colors are ignored"
        );
        assert_eq!(parse_conf("background #fff", "Plain").name, "Plain");
    }

    #[test]
    fn dark_theme_maps_to_its_palette() {
        let v = to_theme_config(&parse_conf(DRACULA, "x"));
        assert_eq!(v["mode"], "dark");
        assert_eq!(v["colors"]["background"], "#282a36");
        assert_eq!(v["colors"]["primary.background"], "#bd93f9");
        assert_eq!(v["colors"]["danger.background"], "#ff5555");
        assert_eq!(v["colors"]["selection.background"], "#44475a");
        // Text on the accent must stay readable.
        let on_primary = parse_hex(v["colors"]["primary.foreground"].as_str().unwrap()).unwrap();
        assert!(contrast(on_primary, parse_hex("#bd93f9").unwrap()) >= 4.5);
    }

    #[test]
    fn light_theme_and_low_contrast_accent() {
        // Blue nearly equal to the background: the accent falls through to cyan.
        let t = parse_conf(
            "background #fdf6e3\nforeground #657b83\ncolor4 #f8f0dc\ncolor12 #fbf3df\ncolor6 #1f6f6a\n",
            "Light",
        );
        let v = to_theme_config(&t);
        assert_eq!(v["mode"], "light");
        assert_eq!(v["colors"]["primary.background"], "#1f6f6a");
    }

    #[test]
    fn secondary_text_stays_readable_on_rows() {
        // Plain black on white: the old 38% mix gave 3.95:1 against the row.
        let t = parse_conf(
            "background #ffffff\nforeground #333333\ncolor4 #0055cc\n",
            "Plain",
        );
        let v = to_theme_config(&t);
        let get = |k: &str| parse_hex(v["colors"][k].as_str().unwrap()).unwrap();
        let muted = get("muted.foreground");
        assert!(contrast(muted, get("background")) >= 4.5);
        assert!(contrast(muted, get("secondary.background")) >= 4.5);
        assert!(contrast(muted, get("list.active.background")) >= 4.5);
    }

    #[test]
    fn theme_set_parses_as_json_and_is_none_when_empty() {
        assert!(theme_set_json(&[]).is_none());
        let json = theme_set_json(&[parse_conf(DRACULA, "x")]).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["themes"][0]["name"], "Dracula");
    }

    #[test]
    fn only_a_zip_becomes_the_cache() {
        let dir = std::env::temp_dir().join(format!("mstodo-kitty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (part, to) = (dir.join("t.zip.part"), dir.join("t.zip"));
        std::fs::write(&part, "<html>rate limited</html>").unwrap();
        assert!(keep_if_zip(&part, &to).is_err());
        assert!(!part.exists() && !to.exists());
        // An empty but valid zip: 22-byte end-of-central-directory record.
        let mut empty = vec![0x50, 0x4b, 0x05, 0x06];
        empty.resize(22, 0);
        std::fs::write(&part, empty).unwrap();
        keep_if_zip(&part, &to).unwrap();
        assert!(to.exists() && !part.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hex_round_trip_and_mix() {
        assert_eq!(hex(parse_hex("#3a7").unwrap()), "#33aa77");
        assert_eq!(hex(mix([0.0; 3], [1.0; 3], 0.5)), "#808080");
        assert!(parse_hex("red").is_none());
    }
}

#[cfg(test)]
mod machine {
    /// Against this machine's `kitten themes` cache: `cargo test -p mstodo-core -- --ignored --nocapture kitty_cache`.
    #[test]
    #[ignore = "needs ~/.cache/kitty/kitty-themes.zip"]
    fn kitty_cache() {
        let themes = super::load_all();
        let dark = themes
            .iter()
            .filter(|t| super::to_theme_config(t)["mode"] == "dark")
            .count();
        let json = super::theme_set_json(&themes).unwrap();
        println!(
            "{} themes ({dark} dark), {} KiB JSON",
            themes.len(),
            json.len() / 1024
        );
        assert!(themes.len() > 400);
        // Every theme whose own text is readable on its background keeps secondary text readable.
        let bad: Vec<_> = themes
            .iter()
            .filter(|t| {
                let v = super::to_theme_config(t);
                let get = |k: &str| super::parse_hex(v["colors"][k].as_str().unwrap()).unwrap();
                let own = super::contrast(get("foreground"), get("secondary.background"));
                let muted = super::contrast(get("muted.foreground"), get("secondary.background"));
                own >= 4.5 && muted < 4.5
            })
            .map(|t| t.name.clone())
            .collect();
        assert!(bad.is_empty(), "low-contrast secondary text: {bad:?}");
    }
}
