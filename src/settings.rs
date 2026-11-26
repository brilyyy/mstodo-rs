// App-managed settings. Kuro: src/settings.js (electron-store), window sizing from src/win.js.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    pub custom: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub always_on_top: bool,
    pub auto_launch: bool,
    pub auto_night_mode: bool,
    pub disable_auto_update_check: bool,
    pub hide_tray: bool,
    pub last_window_state: WindowState,
    pub launch_minimized: bool,
    pub menu_bar_hidden: bool,
    pub mode: Mode,
    pub invert_new_task_position: bool,
    pub request_exit_confirmation: bool,
    /// Hours between update checks.
    pub update_check_period: u32,
    pub use_global_shortcuts: bool,
    pub zoom_factor: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_on_top: false,
            auto_launch: false,
            auto_night_mode: false,
            disable_auto_update_check: false,
            hide_tray: false,
            last_window_state: WindowState::default(),
            launch_minimized: false,
            menu_bar_hidden: false,
            mode: Mode::default(),
            invert_new_task_position: false,
            request_exit_confirmation: true,
            update_check_period: 4,
            use_global_shortcuts: false,
            zoom_factor: 1.0,
        }
    }
}

impl Settings {
    /// Missing keys take defaults. A file that cannot be parsed is moved to `.bak` so it is not lost.
    pub fn load(path: &Path) -> Self {
        let mut settings = match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
                let backup = path.with_extension("json.bak");
                eprintln!(
                    "settings: cannot parse {}, moved to {}: {error}",
                    path.display(),
                    backup.display()
                );
                let _ = fs::rename(path, backup);
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        // Kuro resets this on every start: the menu bar is hidden for one session only.
        settings.menu_bar_hidden = false;
        settings.save(path);
        settings
    }

    pub fn save(&self, path: &Path) {
        if let Err(error) = crate::store::write_json(path, self) {
            eprintln!("settings: cannot write {}: {error}", path.display());
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Geometry {
    pub min_size: (f64, f64),
    pub size: (f64, f64),
    pub position: Option<(f64, f64)>,
}

/// Kuro's `win.defaultOpts`: last size or 90% of the work area, minimum 10% x 30% of it.
pub fn geometry(work_area: (f64, f64), last: &WindowState) -> Geometry {
    let (w, h) = work_area;
    let positive = |v: Option<f64>| v.filter(|v| *v > 0.0);
    Geometry {
        min_size: ((w * 0.1).round(), (h * 0.3).round()),
        size: (
            positive(last.width).unwrap_or((w * 0.9).round()),
            positive(last.height).unwrap_or((h * 0.9).round()),
        ),
        position: last.x.zip(last.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_defaults_from_work_area() {
        let g = geometry((1920.0, 1040.0), &WindowState::default());
        assert_eq!(g.min_size, (192.0, 312.0));
        assert_eq!(g.size, (1728.0, 936.0));
        assert_eq!(g.position, None);
    }

    #[test]
    fn geometry_uses_last_state_and_ignores_zero_size() {
        let last = WindowState {
            x: Some(10.0),
            y: Some(20.0),
            width: Some(800.0),
            height: Some(0.0),
        };
        let g = geometry((1000.0, 1000.0), &last);
        assert_eq!(g.size, (800.0, 900.0));
        assert_eq!(g.position, Some((10.0, 20.0)));
    }

    #[test]
    fn load_fills_defaults_and_resets_menu_bar() {
        let path = crate::store::temp_dir("set-partial").join("settings.json");
        crate::store::write_json(
            &path,
            &serde_json::json!({ "alwaysOnTop": true, "menuBarHidden": true }),
        )
        .unwrap();
        let s = Settings::load(&path);
        assert!(s.always_on_top);
        assert!(!s.menu_bar_hidden);
        assert!(s.request_exit_confirmation);
        assert_eq!(s.update_check_period, 4);
        assert_eq!(Settings::load(&path), s, "saved file round-trips");
    }

    #[test]
    fn unparsable_file_is_backed_up() {
        let path = crate::store::temp_dir("set-bad").join("settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "nope").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert_eq!(
            fs::read_to_string(path.with_extension("json.bak")).unwrap(),
            "nope"
        );
    }
}
