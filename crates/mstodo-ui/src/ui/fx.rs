//! Applies what the logic asked of the window (`app::Effect`) after each handler.

use crate::app::{Effect, Jobs, State};
use rune::Tx;

pub fn drain(state: &mut State, tx: &mut Tx) {
    for effect in state.take_effects() {
        match effect {
            Effect::Focus(key) => tx.focus(key, true),
            Effect::Quit => tx.quit(),
            Effect::Show => {
                if let Jobs::Live(handle) = &state.jobs {
                    handle.open();
                }
            }
            Effect::Minimize => tx.minimize(),
            Effect::Opacity(opacity) => tx.set_window_opacity(opacity),
            Effect::AlwaysOnTop(_on) => {}
            Effect::OpenUrl(url) => {
                if let Err(e) = tx.open_url(&url) {
                    log::warn!("open {url}: {e}");
                }
            }
            Effect::ScrollTo(key) => tx.scroll_into_view(key),
        }
    }
}
