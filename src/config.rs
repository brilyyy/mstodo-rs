// User-editable config: shortcut keys and custom theme. Kuro: src/config.js, src/configs/linux.js.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const DEFAULT_SHORTCUTS: &[(&str, &str)] = &[
    ("add-due-date", "Ctrl+Shift+T"),
    ("set-reminder", "Ctrl+Shift+E"),
    ("set-repeat", "Ctrl+Shift+U"),
    ("add-my-day", "Ctrl+K"),
    ("complete-todo", "Ctrl+Shift+N"),
    ("delete-list", "Ctrl+Shift+D"),
    ("delete-todo", "Ctrl+D"),
    ("global-create-todo", "Ctrl+Alt+C"),
    ("global-search-todo", "Ctrl+Alt+F"),
    ("global-toggle-window", "Ctrl+Alt+A"),
    ("hide-todo", "Ctrl+Shift+H"),
    ("important", "Ctrl+I"),
    ("my-day", "Ctrl+M"),
    ("new-list", "Ctrl+L"),
    ("new-todo", "Ctrl+N"),
    ("planned", "Ctrl+P"),
    ("rename-list", "Ctrl+Y"),
    ("rename-todo", "Ctrl+T"),
    ("return", "Esc"),
    ("settings", "Ctrl+,"),
    ("sign-out", "Ctrl+Alt+Q"),
    ("tasks", "Ctrl+J"),
    ("toggle-dark-mode", "Ctrl+H"),
    ("toggle-custom-mode", "Ctrl+S"),
    ("toggle-sidebar", "Ctrl+B"),
    ("exit", "Ctrl+Q"),
];

pub const DEFAULT_THEME: &[(&str, &str)] = &[
    ("bgPrimary", "#121212"),
    ("bgPrimaryTransparent", "#12121233"),
    ("bgSecondary", "#1F1F1F"),
    ("bgTertiary", "#111"),
    ("bgHover", "#1F1F1F"),
    ("bgHoverSecondary", "#131313"),
    ("bgHoverTertiary", "#333333"),
    ("bgActive", "#232323"),
    ("bgActiveSecondary", "#333333"),
    ("bgActiveTertiary", "#343434"),
    ("bgSeparator", "#333333"),
    ("bgBorder", "#222222"),
    ("bgScrollbar", "#FFFFFF"),
    ("fontColorPrimary", "#CCCCCC"),
    ("fontColorSecondary", "#DDDDDD"),
    ("fontColorTertiary", "#797775"),
    ("fontColorWarning", "#A80000"),
    ("fontColorBrand", "#007262"),
    ("fontColorDanger", "#730000"),
    ("fontColorDisable", "#A19F9D"),
    ("bgDanger", "#fd8888"),
    ("bgBrand", "#007262"),
    ("bgBrandHover", "#1e9484"),
    ("bgBrandHoverSecondary", "#004c52"),
    ("bgBrandSecondary", "#004c52"),
    ("bgBrandDisable", "#303f40 "),
    ("red", "#f35863"),
    ("blue", "#4a7dfd"),
    ("skyblue", "#3cb9e9"),
    ("purple", "#7a45bf"),
    ("green", "#6ec35d"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub shortcut_keys: BTreeMap<String, String>,
    pub theme: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self::from_user(&Value::Null)
    }
}

/// Kuro's `_updateConfig`: user values override defaults, keys the defaults don't know are dropped.
fn merge(defaults: &[(&str, &str)], user: Option<&Value>) -> BTreeMap<String, String> {
    defaults
        .iter()
        .map(|&(key, default)| {
            let value = user
                .and_then(|u| u.get(key))
                .and_then(Value::as_str)
                .unwrap_or(default);
            (key.to_owned(), value.to_owned())
        })
        .collect()
}

impl Config {
    fn from_user(user: &Value) -> Self {
        Self {
            shortcut_keys: merge(DEFAULT_SHORTCUTS, user.get("shortcutKeys")),
            theme: merge(DEFAULT_THEME, user.get("theme")),
        }
    }

    /// Kuro's `_ensureLocalConfig`: create the file with defaults, or rewrite it merged.
    /// A file that is not valid JSON is left untouched (Kuro crashed here) and defaults are used.
    pub fn load(path: &Path) -> Self {
        let user = match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!(
                        "config: {} is not valid JSON, using defaults: {error}",
                        path.display()
                    );
                    return Self::default();
                }
            },
            Err(_) => Value::Null,
        };
        let config = Self::from_user(&user);
        if let Err(error) = crate::store::write_json(path, &config) {
            eprintln!("config: cannot write {}: {error}", path.display());
        }
        config
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "used by menus in stage 3"))]
    pub fn shortcut(&self, name: &str) -> Option<&str> {
        self.shortcut_keys.get(name).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_file_writes_defaults() {
        let path = crate::store::temp_dir("cfg-missing").join("config.json");
        let config = Config::load(&path);
        assert_eq!(config, Config::default());
        assert_eq!(config.shortcut("exit"), Some("Ctrl+Q"));
        assert_eq!(config.theme.len(), DEFAULT_THEME.len());
        let written: Config = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(written, config);
    }

    #[test]
    fn user_values_override_and_unknown_keys_are_dropped() {
        let path = crate::store::temp_dir("cfg-merge").join("config.json");
        crate::store::write_json(
            &path,
            &json!({
                "shortcutKeys": { "exit": "Ctrl+W", "deprecated-thing": "Ctrl+Z", "tasks": 5 },
                "theme": { "red": "#ff0000" },
                "unknownSection": {}
            }),
        )
        .unwrap();
        let config = Config::load(&path);
        assert_eq!(config.shortcut("exit"), Some("Ctrl+W"));
        assert_eq!(config.shortcut("deprecated-thing"), None);
        assert_eq!(
            config.shortcut("tasks"),
            Some("Ctrl+J"),
            "non-string falls back to default"
        );
        assert_eq!(config.theme["red"], "#ff0000");
        assert_eq!(config.theme["blue"], "#4a7dfd");
        let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(written.get("unknownSection").is_none());
        assert!(written["shortcutKeys"].get("deprecated-thing").is_none());
    }

    #[test]
    fn invalid_json_is_kept_and_defaults_used() {
        let path = crate::store::temp_dir("cfg-bad").join("config.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ broken").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ broken");
    }
}
