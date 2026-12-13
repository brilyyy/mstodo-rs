//! Settings, window state, confirmations, the update check.

use super::{Confirm, Dialog, Effect, State};
use mstodo_core::ui_settings::{self, UiSettings};
use mstodo_core::update;
use mstodo_core::window_state::{self, WindowState};
use std::time::Instant;

impl State {
    /// User and kitty themes are read off the UI thread.
    pub fn load_themes(&mut self) {
        self.jobs.spawn(super::themes::load_all, |app, loaded| {
            app.themes = loaded.defs;
            app.kitty_themes = Some(loaded.kitty);
        });
    }

    pub fn save_ui(&self) {
        if let Some(path) = self.ui_path.clone() {
            let ui = self.ui.clone();
            std::thread::spawn(move || {
                if let Err(e) = ui_settings::save(&path, &ui) {
                    log::warn!("saving {}: {e}", path.display());
                }
            });
        }
    }

    /// Change a setting, keep it, and apply what it asks of the window.
    pub fn set_ui(&mut self, change: impl FnOnce(&mut UiSettings)) {
        change(&mut self.ui);
        self.save_ui();
        self.push_opacity();
    }

    /// The window opacity for the current focus: full while focused, the setting while not.
    pub fn target_opacity(&self) -> f32 {
        if self.focused {
            1.
        } else {
            f32::from(self.ui.unfocused_opacity) / 100.
        }
    }

    pub fn push_opacity(&mut self) {
        self.push(Effect::Opacity(self.target_opacity()));
    }

    /// The window gained or lost focus.
    pub fn on_focus(&mut self, focused: bool) {
        self.focused = focused;
        self.push_opacity();
    }

    /// Remember the size; it is written once resizing has paused (`tick`), not on every frame of a drag.
    pub fn on_resize(&mut self, width: f32, height: f32, maximized: bool) {
        self.viewport = (width, height);
        let seen = WindowState {
            width,
            height,
            maximized,
        };
        if self.window_state != Some(seen) {
            self.window_state = Some(seen);
            self.window_dirty = Some(Instant::now());
        }
    }

    /// Write the size now if it changed since the last write.
    pub(super) fn save_window_state(&mut self) {
        self.window_dirty = None;
        if let (Some(path), Some(state)) = (window_state::default_path(), self.window_state)
            && let Err(e) = window_state::save(&path, &state)
        {
            log::warn!("saving {}: {e}", path.display());
        }
    }

    /// The user said yes to the open confirmation.
    pub fn confirm_yes(&mut self) {
        let Dialog::Confirm(what) = std::mem::take(&mut self.dialog) else {
            return;
        };
        match what {
            Confirm::DeleteTask(id) => self.delete_task(&id),
            Confirm::DeleteList(id) => self.delete_list(id),
        }
    }

    /// Ask GitHub for the latest release; `manual` also says when there is nothing new.
    pub fn check_update(&mut self, manual: bool) {
        self.jobs
            .spawn(update::latest, move |app, result| match result {
                Ok(Some(release))
                    if update::newer(env!("CARGO_PKG_VERSION"), &release.tag_name) =>
                {
                    app.update = Some(release);
                }
                Ok(_) if manual => {
                    app.info(format!(
                        "mstodo {} is the latest version",
                        env!("CARGO_PKG_VERSION")
                    ));
                }
                Ok(_) => {}
                Err(e) => {
                    log::warn!("update check: {e}");
                    if manual {
                        app.toast(format!("Couldn't check for updates: {e}"));
                    }
                }
            });
    }

    /// The new release's download page.
    pub fn open_update(&mut self) {
        if let Some(release) = &self.update {
            let url = release.download_url().to_string();
            self.push(Effect::OpenUrl(url));
        }
    }
}

impl State {
    /// macOS: keep the window above the others (or back to normal).
    pub fn toggle_pin(&mut self) {
        self.pinned = !self.pinned;
        self.push(Effect::AlwaysOnTop(self.pinned));
    }

    /// Show the sign-in page, for when the wait on a token gets long.
    pub fn reveal_sign_in(&mut self) {
        if let Some(signin) = &mut self.signin {
            signin.reveal();
        }
    }
}

impl State {
    /// Whether the close button hides the window rather than quitting: macOS always (the Dock
    /// icon brings it back), Windows with a tray icon, Linux never.
    pub fn close_hides(&self) -> bool {
        cfg!(target_os = "macos") || (cfg!(windows) && self.tray)
    }
}
