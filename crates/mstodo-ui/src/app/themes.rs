//! Themes as plain data: the two built-in ones, the user's JSON theme sets and every kitty theme,
//! all in one shape (name, dark or light, color key → hex) that the UI turns into a palette.
//! Nothing is bundled from kitty: its collection mixes licenses, this project is MIT (ADR-022).

use mstodo_core::kitty;
use mstodo_core::ui_settings::{self, DARK, LIGHT};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeDef {
    pub name: String,
    pub dark: bool,
    /// Keys as in the kitty converter's output (`background`, `primary.background`, ...).
    pub colors: BTreeMap<String, String>,
}

/// The built-in themes, written as kitty confs so they get the same derived surfaces.
pub fn builtin(dark: bool) -> ThemeDef {
    let conf = if dark {
        "## name: Dark\nbackground #15161a\nforeground #d8dae0\ncolor1 #e06c75\ncolor2 #98c379\ncolor3 #e5c07b\ncolor4 #61afef\ncolor5 #c678dd\ncolor6 #56b6c2\n"
    } else {
        "## name: Light\nbackground #fafafa\nforeground #24292f\ncolor1 #cf222e\ncolor2 #1a7f37\ncolor3 #9a6700\ncolor4 #0969da\ncolor5 #8250df\ncolor6 #1b7c83\n"
    };
    let defs = parse_set(&format!(
        "{{\"themes\":[{}]}}",
        kitty::to_theme_config(&kitty::parse_conf(conf, "builtin"))
    ));
    defs.into_iter().next().expect("the built-in theme parses")
}

/// A theme-set JSON (`{"themes": [{"name", "mode", "colors"}]}`) as definitions.
pub fn parse_set(json: &str) -> Vec<ThemeDef> {
    let Ok(Value::Object(set)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(Value::Array(themes)) = set.get("themes") else {
        return Vec::new();
    };
    themes
        .iter()
        .filter_map(|t| {
            let name = t.get("name")?.as_str()?.to_string();
            let dark = t.get("mode").and_then(Value::as_str) == Some("dark");
            let colors = t
                .get("colors")?
                .as_object()?
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect();
            Some(ThemeDef { name, dark, colors })
        })
        .collect()
}

pub struct Loaded {
    pub defs: Vec<ThemeDef>,
    /// Number of kitty themes found; 0 means kitty or `kitten themes` never ran here.
    pub kitty: usize,
}

/// Blocking: the user's JSON themes first (they win a name clash), then every kitty theme.
pub fn load_all() -> Loaded {
    let mut defs = Vec::new();
    if let Some(dir) = ui_settings::themes_dir()
        && let Ok(entries) = std::fs::read_dir(&dir)
    {
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_some_and(|x| x == "json")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                defs.extend(parse_set(&text));
            }
        }
    }
    let themes = kitty::load_all();
    if let Some(json) = kitty::theme_set_json(&themes) {
        let known: Vec<String> = defs.iter().map(|d| d.name.clone()).collect();
        defs.extend(
            parse_set(&json)
                .into_iter()
                .filter(|d| !known.contains(&d.name)),
        );
    }
    Loaded {
        defs,
        kitty: themes.len(),
    }
}

/// The theme for the `theme` setting: `light`, `dark`, a name from `defs`, else the system's.
pub fn pick(setting: &str, system_dark: bool, defs: &[ThemeDef]) -> ThemeDef {
    match setting {
        LIGHT => builtin(false),
        DARK => builtin(true),
        name => defs
            .iter()
            .find(|d| d.name == name)
            .cloned()
            .unwrap_or_else(|| builtin(system_dark)),
    }
}

/// Themes the user can pick by name, with whether each is dark, sorted by name.
pub fn choices(defs: &[ThemeDef]) -> Vec<(String, bool)> {
    let mut named: Vec<_> = defs.iter().map(|d| (d.name.clone(), d.dark)).collect();
    named.sort_by_key(|(name, _)| name.to_lowercase());
    named
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_themes_have_the_keys_the_palette_reads() {
        for dark in [false, true] {
            let theme = builtin(dark);
            assert_eq!(theme.dark, dark);
            for key in [
                "background",
                "foreground",
                "muted.foreground",
                "primary.background",
                "danger.background",
                "list.hover.background",
                "sidebar.background",
            ] {
                assert!(theme.colors.contains_key(key), "{key}");
            }
        }
    }

    #[test]
    fn kitty_themes_become_definitions() {
        let conf = "## name: Paper\nforeground #1c1c1c\nbackground #f2eede\ncolor4 #1e6fcc\n";
        let json = kitty::theme_set_json(&[kitty::parse_conf(conf, "paper")]).unwrap();
        let defs = parse_set(&json);
        assert_eq!((defs[0].name.as_str(), defs[0].dark), ("Paper", false));
    }

    #[test]
    fn picking_falls_back_to_the_system_theme() {
        assert!(pick("system", true, &[]).dark);
        assert!(!pick("gone", false, &[]).dark);
    }
}
