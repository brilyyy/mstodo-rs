//! The bar at the top, the status bar at the bottom, the notice banner, the narrow drawer.

use super::icons::icon;
use super::layout::Layout;
use super::sidebar::sidebar;
use super::theme::Look;
use super::widgets::{act, button, icon_button};
use crate::app::view::{Icon, NavVm, StatusVm};
use crate::app::{Dialog, State};
use rune::{Cursor, El, col, el, row, text};

pub fn title_bar(state: &State, layout: Layout, look: &Look) -> El {
    let pal = &look.pal;
    let mut left = row().gap(4.).center_y();
    if layout == Layout::Narrow {
        left = left.child(icon_button(
            "lists",
            if state.drawer_open {
                Icon::Close
            } else {
                Icon::Menu
            },
            if state.drawer_open {
                "Hide lists (Ctrl+B)"
            } else {
                "Show lists (Ctrl+B)"
            },
            pal.fg,
            look,
            act(|s: &mut State| s.drawer_open = !s.drawer_open),
        ));
    }
    left = left
        .child(text("mstodo").font(look.ty.title).color(pal.fg))
        .child(
            text(format!("~/{}", state.view_title()))
                .font(look.ty.body)
                .color(pal.muted),
        );
    let mut right = row()
        .gap(4.)
        .child(icon_button(
            "about",
            Icon::Info,
            "About mstodo",
            pal.muted,
            look,
            act(|s: &mut State| s.dialog = Dialog::About),
        ))
        .child(icon_button(
            "settings",
            Icon::Settings,
            "Settings (Ctrl+,)",
            pal.muted,
            look,
            act(|s: &mut State| s.dialog = Dialog::Settings),
        ));
    if cfg!(target_os = "macos") {
        let pinned = state.pinned;
        right = right.child(icon_button(
            "pin",
            if pinned { Icon::PinOff } else { Icon::Pin },
            if pinned {
                "Unpin from top"
            } else {
                "Keep on top"
            },
            if pinned {
                pal.legible(pal.accent)
            } else {
                pal.muted
            },
            look,
            act(State::toggle_pin),
        ));
    }
    row()
        .key("title-bar")
        .w_full()
        .h(40.)
        .px(8.)
        .justify_between()
        .center_y()
        .fill(pal.sidebar)
        .border_sides([0., 0., 1., 0.], pal.border)
        .child(left)
        .child(right)
}

fn status_line(vm: &StatusVm, look: &Look) -> El {
    let pal = &look.pal;
    let mut line = row().grow(1.).shrink().gap(8.).center_y().child(
        text(vm.text.clone())
            .font(look.ty.small)
            .color(if vm.error {
                pal.tone(crate::app::view::Tone::Danger)
            } else {
                pal.muted
            })
            .truncate()
            .grow(1.)
            .shrink(),
    );
    if vm.offer_sign_in {
        line = line.child(button(
            "show-sign-in",
            "Show sign-in page",
            look,
            act(State::reveal_sign_in),
        ));
    }
    line.child(icon_button(
        "sync",
        Icon::Refresh,
        "Sync now (Ctrl+R)",
        pal.muted,
        look,
        act(State::sync),
    ))
}

pub fn status_bar(state: &State, layout: Layout, typing: bool, look: &Look) -> El {
    let pal = &look.pal;
    let hints = if state.selected.is_some() {
        match (layout, typing) {
            (Layout::Narrow, true) => "Esc exit",
            (Layout::Narrow, false) => "Tab  ? help",
            (_, true) => "Tab next  Ctrl+S save note  Esc exit",
            (_, false) => "Tab focus  e title  u due  i step  n note  ? help",
        }
    } else if layout == Layout::Narrow {
        ": cmd  ? help"
    } else {
        "j/k move  x done  e edit  h/l pane  : cmd  ? help"
    };
    let mut bar = row()
        .key("status-bar")
        .w_full()
        .h(28.)
        .pr(8.)
        .gap(8.)
        .center_y()
        .fill(pal.sidebar)
        .border_sides([1., 0., 0., 0.], pal.border)
        .child(
            row().h_full().px(12.).center().fill(pal.accent).child(
                text(state.mode(typing))
                    .font(look.ty.title)
                    .color(pal.accent_fg),
            ),
        )
        .child(status_line(&state.status_vm(), look));
    if let Some(release) = &state.update {
        bar = bar.child(
            row()
                .key("update")
                .role("button")
                .label("A new version is out: download it")
                .help("A new version is out: download it")
                .px(8.)
                .radius(4.)
                .fill(pal.accent)
                .cursor(Cursor::Pointer)
                .on_press(act(State::open_update))
                .child(
                    text(format!("⬆ {}", release.tag_name))
                        .font(look.ty.small)
                        .color(pal.accent_fg),
                ),
        );
    }
    bar.child(text(hints).font(look.ty.small).color(pal.muted))
}

/// A failure or news from the logic, top right, until it expires.
pub fn notice(state: &State, look: &Look) -> Option<El> {
    let n = state.notice.as_ref()?;
    let width = (look.window.0 - 32.).min(420.);
    let pal = &look.pal;
    let edge = if n.error {
        pal.tone(crate::app::view::Tone::Danger)
    } else {
        pal.accent
    };
    Some(
        el().pin(Some(look.window.0 - width - 16.), Some(48.), None, None)
            .child(
                row()
                    .key("notice")
                    .role("alert")
                    .w(width)
                    .center_y()
                    .padding(12.)
                    .gap(8.)
                    .radius(6.)
                    .fill(pal.popover)
                    .border(1., edge)
                    .shadow(
                        6.,
                        20.,
                        rune::Color {
                            r: 0.,
                            g: 0.,
                            b: 0.,
                            a: 0.3,
                        },
                    )
                    .child(
                        text(n.text.clone())
                            .font(look.ty.body)
                            .color(pal.fg)
                            .wrap()
                            .grow(1.)
                            .shrink(),
                    )
                    .child(icon_button(
                        "dismiss-notice",
                        Icon::Close,
                        "Dismiss",
                        pal.muted,
                        look,
                        act(|s: &mut State| s.notice = None),
                    )),
            ),
    )
}

/// The sidebar over the content of a narrow window; a click beside it closes it.
pub fn drawer(state: &State, nav: &NavVm, look: &Look) -> El {
    el().key("drawer")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .child(
            el().key("scrim")
                .pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .fill(look.pal.scrim)
                .on_press(act(|s: &mut State| s.drawer_open = false)),
        )
        .child(
            col()
                .pin(Some(0.), Some(0.), None, Some(0.))
                .shadow(
                    0.,
                    24.,
                    rune::Color {
                        r: 0.,
                        g: 0.,
                        b: 0.,
                        a: 0.4,
                    },
                )
                .child(sidebar(state, nav, look)),
        )
}

#[allow(dead_code)]
fn unused() {
    let _ = icon;
}
