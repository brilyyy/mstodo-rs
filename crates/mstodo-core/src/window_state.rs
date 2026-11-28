//! Size and maximized state of the main window, restored on the next start.
//! Machine-written state, so it lives apart from the hand-edited `ui.toml`:
//! `$XDG_STATE_HOME/mstodo-rs/window.toml` (else `~/.local/state/...`).
//! No position: Wayland does not tell an app where its window is, the compositor places it.

use crate::snapshot::write_private;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Smallest window the layout works in (portrait, ADR-022); also the window's minimum size.
pub const MIN_SIZE: (f32, f32) = (360., 480.);
/// First start: wide layout.
pub const DEFAULT_SIZE: (f32, f32) = (1100., 760.);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    /// Logical pixels. While maximized: the size to go back to.
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        WindowState {
            width: DEFAULT_SIZE.0,
            height: DEFAULT_SIZE.1,
            maximized: false,
        }
    }
}

impl WindowState {
    /// The size to open with: at least `MIN_SIZE`, at most the display (a smaller monitor than last
    /// time must not give a window that does not fit). A garbage value falls back to the default.
    pub fn fit(&self, display: Option<(f32, f32)>) -> (f32, f32) {
        let pick = |value: f32, default: f32, min: f32, max: Option<f32>| {
            let value = if value.is_finite() { value } else { default };
            // A display smaller than the minimum cannot be helped: the minimum wins.
            max.map_or(value, |max| value.min(max)).max(min)
        };
        (
            pick(self.width, DEFAULT_SIZE.0, MIN_SIZE.0, display.map(|d| d.0)),
            pick(
                self.height,
                DEFAULT_SIZE.1,
                MIN_SIZE.1,
                display.map(|d| d.1),
            ),
        )
    }
}

pub fn default_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("mstodo-rs").join("window.toml"))
}

/// A missing or unreadable file gives the defaults. It is only state: the next save replaces it.
pub fn load(path: &Path) -> WindowState {
    let Ok(text) = fs::read_to_string(path) else {
        return WindowState::default();
    };
    toml::from_str(&text)
        .inspect_err(|e| log::warn!("{} is invalid, using defaults: {e}", path.display()))
        .unwrap_or_default()
}

pub fn save(path: &Path, state: &WindowState) -> std::io::Result<()> {
    let text = toml::to_string(state).map_err(std::io::Error::other)?;
    write_private(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(width: f32, height: f32) -> WindowState {
        WindowState {
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn fit_keeps_a_sane_size_and_clamps_the_rest() {
        let display = Some((1920., 1080.));
        assert_eq!(state(800., 600.).fit(display), (800., 600.));
        // Too small: the layout's minimum. Too big (monitor changed): the display.
        assert_eq!(state(100., 100.).fit(display), MIN_SIZE);
        assert_eq!(state(5000., 4000.).fit(display), (1920., 1080.));
        // Unknown display: only the minimum applies.
        assert_eq!(state(5000., 4000.).fit(None), (5000., 4000.));
        // A display smaller than the minimum does not push the window under it.
        assert_eq!(state(800., 600.).fit(Some((300., 300.))), MIN_SIZE);
        // Garbage from a hand-edited file.
        assert_eq!(state(f32::NAN, f32::INFINITY).fit(display), DEFAULT_SIZE);
    }

    #[test]
    fn load_save_round_trip_and_bad_files() {
        let dir = std::env::temp_dir().join(format!("mstodo-window-{}", std::process::id()));
        let path = dir.join("sub").join("window.toml");
        assert_eq!(load(&path), WindowState::default());

        let saved = WindowState {
            width: 420.,
            height: 900.5,
            maximized: true,
        };
        save(&path, &saved).unwrap();
        assert_eq!(load(&path), saved);

        fs::write(&path, "width = \"wide\"").unwrap();
        assert_eq!(load(&path), WindowState::default());
        // A partial file is as bad as a broken one: all three fields or the defaults.
        fs::write(&path, "width = 500.0").unwrap();
        assert_eq!(load(&path), WindowState::default());
        fs::remove_dir_all(dir).unwrap();
    }
}
