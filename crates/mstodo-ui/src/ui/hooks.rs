//! Window-level hooks: keys, focus, size.

use super::fx;
use crate::app::{Dialog, State};
use rune::{CloseResponse, Key, KeyEvent, Tx, WindowGeometry};

/// Every key before anything that has focus: shortcuts, and Escape leaving a text field.
pub fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let typing = tx.text_focused();
    state.typing = typing;
    if state.selected.is_some()
        && matches!(state.dialog, Dialog::None)
        && !(state.drawer_open && state.layout() == super::layout::Layout::Narrow)
        && let Some(handled) = detail_key(state, event, tx)
    {
        state.pending_key = None;
        fx::drain(state, tx);
        return handled;
    }
    let leave_field = typing && event.key == Key::Escape && matches!(state.dialog, Dialog::None);
    let selected = state.selected.clone();
    let handled = if leave_field {
        state.typing = false;
        tx.focus("root", false);
        true
    } else {
        state.on_key(event, typing)
    };
    if selected != state.selected && tx.focus_within("detail") {
        tx.focus("root", false);
    }
    fx::drain(state, tx);
    handled
}

pub fn on_focus(state: &mut State, focused: bool, tx: &mut Tx) {
    state.on_focus(focused);
    fx::drain(state, tx);
}

/// The applied size: remembered for the next start, and the layout follows it.
pub fn on_geometry(state: &mut State, geometry: WindowGeometry, _tx: &mut Tx) -> bool {
    let scale = geometry.scale_factor.max(0.5) as f32;
    let (w, h) = geometry.physical_size;
    if w > 0 && h > 0 {
        state.on_resize(w as f32 / scale, h as f32 / scale, geometry.maximized);
    }
    false
}

/// The close button: hide where the app stays reachable (macOS Dock, Windows tray), else quit.
pub fn on_close_request(state: &mut State, tx: &mut Tx) -> CloseResponse {
    if state.close_hides() {
        CloseResponse::Close
    } else {
        state.quit();
        fx::drain(state, tx);
        CloseResponse::Defer
    }
}

/// Some(false) lets Rune activate a control before the global task shortcuts.
fn detail_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> Option<bool> {
    let focused = tx.focused();
    if tx.text_focused() && !tx.focus_within("detail") {
        return None;
    }
    let token = crate::app::keys::token(event);
    if token.as_deref() == Some("ctrl-s") {
        if !tx.key_repeat() {
            state.save_note();
        }
        return Some(true);
    }
    let tab = event.key == Key::Tab && !event.mods.ctrl && !event.mods.cmd && !event.mods.alt;
    if tx.focus_within("detail") && matches!(token.as_deref(), Some("enter" | "space")) {
        return Some(false);
    }
    if tab {
        let task = state.store.task(state.selected.as_deref()?)?;
        let mut controls: Vec<String> = [
            "title",
            "status",
            "my-day",
            "important",
            "due",
            "remind",
            "repeat",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        controls.extend(
            task.subtasks
                .iter()
                .map(|step| format!("check-{}", step.id)),
        );
        controls.extend(["new-step", "note", "save-note", "delete-task"].map(String::from));
        let current = controls.iter().position(|k| Some(k.as_str()) == focused);
        let len = controls.len();
        let next = if event.mods.shift {
            (current.unwrap_or(0) + len - 1) % len
        } else {
            current.map_or(0, |i| (i + 1) % len)
        };
        focus_detail(state, tx, &controls[next]);
        return Some(true);
    }
    if tx.text_focused() {
        return None;
    }
    let key = match token.as_deref()? {
        "n" => "note",
        "i" => "new-step",
        "u" => "due",
        "e" => "title",
        _ => return None,
    };
    focus_detail(state, tx, key);
    Some(true)
}

fn focus_detail(state: &mut State, tx: &mut Tx, key: &str) {
    state.typing = matches!(key, "title" | "new-step" | "note" | "due");
    tx.focus(key, true);
    tx.scroll_into_view(key);
}
