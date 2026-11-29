//! Look of the window, set in the settings dialog: theme, font, translucency while unfocused.
//! Kept in `$XDG_CONFIG_HOME/mstodo-rs/ui.toml`; user themes in `.../mstodo-rs/themes/*.json`.

use crate::paths::{self, Dir};
use crate::snapshot::write_private;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const SYSTEM: &str = "system";
pub const LIGHT: &str = "light";
pub const DARK: &str = "dark";
pub const FONT_SIZES: [f32; 7] = [13., 14., 15., 16., 17., 18., 20.];
/// Window opacity while unfocused, in percent: 0 to 100 in steps of 5; 100 is off.
pub const OPACITY_STEP: f32 = 5.;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// `system`, `light`, `dark`, or the name of a theme from the themes directory.
    pub theme: String,
    /// Font family; none means the theme's, else a monospace font.
    pub font: Option<String>,
    pub font_size: f32,
    pub unfocused_opacity: u8,
    /// The list shown at startup: `important`, `planned`, or a list id; none means My Day.
    pub default_list: Option<String>,
    /// Look for a newer release on GitHub at startup.
    pub check_updates: bool,
    /// Custom lists' icons: list id → icon name (the UI's set). Local only; not synced.
    pub list_icons: BTreeMap<String, String>,
}

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings {
            theme: SYSTEM.into(),
            font: None,
            font_size: 16.,
            unfocused_opacity: 100,
            default_list: None,
            check_updates: true,
            list_icons: BTreeMap::new(),
        }
    }
}

impl UiSettings {
    /// Values a hand-edited file may hold out of range, pulled back in.
    fn clamped(mut self) -> Self {
        self.font_size = self.font_size.clamp(FONT_SIZES[0], 24.);
        self.unfocused_opacity = self.unfocused_opacity.min(100);
        self.font = self.font.filter(|f| !f.trim().is_empty());
        self
    }
}

fn config_dir() -> Option<PathBuf> {
    Some(paths::base(Dir::Config)?.join("mstodo-rs"))
}

pub fn default_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("ui.toml"))
}

pub fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join("themes"))
}

fn parse(text: &str) -> Result<UiSettings, toml::de::Error> {
    toml::from_str::<UiSettings>(text).map(UiSettings::clamped)
}

/// A missing file gives the defaults; an unreadable one too, and it is left as it is.
pub fn load(path: &Path) -> UiSettings {
    let Ok(text) = fs::read_to_string(path) else {
        return UiSettings::default();
    };
    parse(&text)
        .inspect_err(|e| log::warn!("{} is invalid, using defaults: {e}", path.display()))
        .unwrap_or_default()
}

/// A file that does not parse is kept as `ui.toml.invalid` before it is replaced.
pub fn save(path: &Path, settings: &UiSettings) -> std::io::Result<()> {
    if let Ok(text) = fs::read_to_string(path)
        && parse(&text).is_err()
    {
        let mut kept = path.as_os_str().to_owned();
        kept.push(".invalid");
        fs::rename(path, &kept)?;
        log::warn!("kept the invalid settings file as {}", kept.display());
    }
    let text = toml::to_string(settings).map_err(std::io::Error::other)?;
    write_private(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_merges_with_defaults_and_clamps() {
        let s = parse("theme = \"dark\"\nunfocused_opacity = 200\nfont = \" \"").unwrap();
        assert_eq!(s.theme, DARK);
        assert_eq!(s.unfocused_opacity, 100);
        assert_eq!(s.font, None);
        assert_eq!(s.font_size, 16.);
        assert!(s.check_updates);
        assert!(parse("font_size = \"big\"").is_err());
    }

    #[test]
    fn load_save_and_invalid_file() {
        let dir = std::env::temp_dir().join(format!("mstodo-ui-settings-{}", std::process::id()));
        let path = dir.join("sub").join("ui.toml");
        assert_eq!(load(&path), UiSettings::default());

        let custom = UiSettings {
            theme: "Solarized".into(),
            font: Some("Noto Sans".into()),
            font_size: 14.,
            unfocused_opacity: 80,
            default_list: Some("planned".into()),
            check_updates: false,
            list_icons: [("AQMk".to_string(), "rocket".to_string())].into(),
        };
        save(&path, &custom).unwrap();
        assert_eq!(load(&path), custom);
        #[cfg(unix)]
        {
            let perms = fs::metadata(&path).unwrap().permissions();
            assert_eq!(
                std::os::unix::fs::PermissionsExt::mode(&perms) & 0o777,
                0o600
            );
        }

        fs::write(&path, "theme = [").unwrap();
        assert_eq!(load(&path), UiSettings::default());
        assert!(path.exists(), "loading never touches an invalid file");
        save(&path, &custom).unwrap();
        let kept = dir.join("sub").join("ui.toml.invalid");
        assert_eq!(fs::read_to_string(kept).unwrap(), "theme = [");
        assert_eq!(load(&path), custom);
        fs::remove_dir_all(dir).unwrap();
    }
}
