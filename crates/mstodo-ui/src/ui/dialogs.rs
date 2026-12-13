//! Dialogs over the window: palette, chooser, settings, shortcuts, about, confirm.

use super::icons::icon;
use super::theme::Look;
use super::widgets::{act, button, icon_button, key_cap};
use crate::app::keys;
use crate::app::{Confirm, Dialog, PickKind, State};
use rune::tok::radius;
use rune::{Color, El, Key, KeyEvent, ScrollSpec, Tx, col, row, text, text_input};

fn close(state: &mut State) {
    state.dialog = Dialog::None;
}

/// The dim layer, the centered box, focus trapped inside, Escape closes.
fn frame(key: &'static str, look: &Look, top: Option<f32>, width: f32, content: El) -> El {
    let pal = &look.pal;
    let boxed = col()
        .key(key)
        .role("dialog")
        .w(width)
        .max_w(look.window.0 - 24.)
        .max_h(look.window.1 - top.unwrap_or(12.) - 12.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .padding(16.)
        .gap(12.)
        .radius(radius::LG)
        .fill(pal.popover)
        .border(1., pal.border)
        .shadow(
            12.,
            28.,
            Color {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.4,
            },
        )
        .modal_tx(true, |s: &mut State, tx: &mut Tx| {
            close(s);
            tx.focus("root", false);
        })
        .on_escape(|s: &mut State, tx: &mut Tx| {
            close(s);
            tx.focus("root", false);
        })
        .child(content);
    let mut layer = col()
        .key("dialog-layer")
        .pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .fill(pal.scrim);
    layer = match top {
        Some(top) => layer.items_center().pt(top),
        None => layer.center(),
    };
    layer.child(boxed)
}

fn title_row(label: &str, look: &Look) -> El {
    text(label.to_string())
        .font(look.ty.title)
        .color(look.pal.fg)
}

/// A search field with a list under it; arrows move, Enter takes the row, a press takes it too.
fn searchable(
    state: &State,
    look: &Look,
    rows: Vec<(El, bool)>,
    placeholder: &str,
    on_enter: fn(&mut State),
) -> El {
    let pal = &look.pal;
    let input = text_input(&state.inputs.palette, look.ty.body)
        .key("palette")
        .label(placeholder.to_string())
        .placeholder(placeholder, pal.muted)
        .color(pal.fg)
        .autofocus()
        .w_full()
        .h(36.)
        .py(look.ty.input_padding(36.))
        .px(8.)
        .radius(radius::SM)
        .border(1., pal.field_border)
        .focus_border(pal.accent)
        .on_edit(|s: &mut State| &mut s.inputs.palette)
        .on_input_change(|s: &mut State, _| s.palette_reset());
    let mut list = col().w_full().gap(2.);
    for (row_el, _) in rows {
        list = list.child(row_el);
    }
    col()
        .w_full()
        .gap(8.)
        .on_key_preview(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            let handled = match ev.key {
                Key::Down => {
                    s.palette_move(true);
                    true
                }
                Key::Up => {
                    s.palette_move(false);
                    true
                }
                Key::Enter => {
                    on_enter(s);
                    true
                }
                _ => false,
            };
            super::fx::drain(s, tx);
            handled
        })
        .child(input)
        .child(
            col()
                .w_full()
                .max_h(420_f32.min(look.window.1 - 176.))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        )
}

#[allow(clippy::too_many_arguments)]
fn option_row(
    key: String,
    label: String,
    hint: &'static str,
    glyph: Option<crate::app::view::Icon>,
    selected: bool,
    current: bool,
    look: &Look,
    run: impl Fn(&mut State) + 'static,
) -> El {
    let pal = &look.pal;
    let mut r = row()
        .key(key)
        .role("option")
        .w_full()
        .h(32.)
        .px(8.)
        .gap(8.)
        .center_y()
        .radius(radius::SM)
        .fill(if selected {
            pal.active
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(pal.hover)
        .on_press(act(run));
    if let Some(g) = glyph {
        r = r.child(icon(g, 16., pal.muted));
    }
    r = r.child(
        text(label)
            .font(look.ty.body)
            .color(pal.fg)
            .truncate()
            .grow(1.)
            .shrink(),
    );
    if current {
        r = r.child(
            text("✓")
                .font(look.ty.body)
                .color(pal.tone(crate::app::view::Tone::Ok)),
        );
    }
    if !hint.is_empty() {
        r = r.child(key_cap(hint, look));
    }
    r
}

fn palette(state: &State, look: &Look) -> El {
    let rows = state.palette_rows();
    let at = state.palette.at.min(rows.len().saturating_sub(1));
    let mut built = Vec::new();
    let mut group = "";
    for (i, e) in rows.into_iter().enumerate() {
        if e.group != group {
            group = e.group;
            built.push((
                text(e.group.to_string())
                    .font(look.ty.small)
                    .color(look.pal.muted)
                    .px(8.)
                    .pt(6.),
                false,
            ));
        }
        let run = e.run.clone();
        let el = option_row(
            format!("palette-{i}"),
            e.label.clone(),
            e.hint,
            e.icon,
            i == at,
            false,
            look,
            move |s| {
                s.dialog = Dialog::None;
                run(s);
            },
        );
        built.push((el, i == at));
    }
    frame(
        "palette-dialog",
        look,
        Some(56.),
        560.,
        searchable(
            state,
            look,
            built,
            "Go to a list or run a command…",
            State::palette_run,
        ),
    )
}

fn chooser(state: &State, kind: PickKind, look: &Look) -> El {
    let options = state.pick_options(kind);
    let at = state.palette.at.min(options.len().saturating_sub(1));
    let rows = options
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let index = o.index;
            (
                option_row(
                    format!("pick-{index}"),
                    o.label.clone(),
                    "",
                    None,
                    i == at,
                    o.current,
                    look,
                    move |s| s.pick(kind, index),
                ),
                i == at,
            )
        })
        .collect();
    let body = col()
        .w_full()
        .gap(8.)
        .child(
            row()
                .gap(8.)
                .center_y()
                .child(button(
                    "pick-back",
                    "‹ Settings",
                    look,
                    act(|s: &mut State| s.dialog = Dialog::Settings),
                ))
                .child(title_row(kind.title(), look)),
        )
        .child(searchable(state, look, rows, "Search", State::pick_run));
    frame("pick-dialog", look, Some(56.), 560., body)
}

fn stepper(
    label: String,
    key: &'static str,
    look: &Look,
    minus: impl Fn(&mut State) + 'static,
    plus: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .w_full()
        .gap(8.)
        .center_y()
        .child(
            text(label)
                .font(look.ty.body)
                .color(look.pal.fg)
                .wrap()
                .grow(1.)
                .shrink(),
        )
        .child(button(format!("{key}-down"), "−", look, act(minus)))
        .child(button(format!("{key}-up"), "+", look, act(plus)))
}

fn setting(kind: PickKind, state: &State, look: &Look) -> El {
    let mut c = col()
        .w_full()
        .gap(4.)
        .child(text(kind.title()).font(look.ty.body).color(look.pal.fg))
        .child(
            button(
                format!("setting-{}", kind.title()),
                &state.setting_label(kind),
                look,
                act(move |s: &mut State| s.open_pick(kind)),
            )
            .w_full(),
        );
    if kind == PickKind::Theme {
        c = c.child(
            text(state.theme_note())
                .font(look.ty.small)
                .color(look.pal.muted)
                .wrap(),
        );
    }
    c
}

fn settings(state: &State, look: &Look) -> El {
    let ui = &state.ui;
    let opacity = match ui.unfocused_opacity {
        100 => "Opacity while another window has focus: off".to_string(),
        v => format!("Opacity while another window has focus: {v}%"),
    };
    let body = col()
        .w_full()
        .gap(if look.window.1 <= 520. { 10. } else { 16. })
        .child(title_row("Settings", look))
        .child(setting(PickKind::Theme, state, look))
        .child(setting(PickKind::DefaultList, state, look))
        .child(setting(PickKind::Font, state, look))
        .child(setting(PickKind::Updates, state, look))
        .child(stepper(
            format!("Text size: {} px", ui.font_size),
            "size",
            look,
            |s| s.adjust_font_size(-1.),
            |s| s.adjust_font_size(1.),
        ))
        .child(stepper(
            opacity,
            "opacity",
            look,
            |s| s.adjust_opacity(-1),
            |s| s.adjust_opacity(1),
        ));
    frame("settings-dialog", look, None, 440., body)
}

fn help(look: &Look) -> El {
    let pal = &look.pal;
    let mut sections = col().w_full().gap(16.);
    for (name, rows) in keys::help() {
        let mut section = col().w_full().gap(4.).child(
            text(format!("## {}", name.to_lowercase()))
                .font(look.ty.title)
                .color(pal.legible(pal.accent)),
        );
        for (shown, what) in rows {
            let mut caps = row()
                .w((look.window.0 * 0.35).min(170.))
                .wrap()
                .items_start()
                .gap(4.);
            for cap in shown.split("  ") {
                caps = caps.child(key_cap(cap, look));
            }
            section = section.child(
                row().w_full().gap(12.).items_start().child(caps).child(
                    text(*what)
                        .font(look.ty.small)
                        .color(pal.muted)
                        .wrap()
                        .grow(1.)
                        .shrink(),
                ),
            );
        }
        sections = sections.child(section);
    }
    let body = col()
        .w_full()
        .gap(12.)
        .child(title_row("Keyboard shortcuts", look))
        .child(
            col()
                .w_full()
                .max_h(520_f32.min(look.window.1 - 96.))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(sections),
        );
    frame("help-dialog", look, None, 600., body)
}

fn about(look: &Look) -> El {
    let pal = &look.pal;
    let line = |t: &str| {
        text(t.to_string())
            .font(look.ty.small)
            .color(pal.muted)
            .wrap()
    };
    let body = col()
        .w_full()
        .gap(12.)
        .child(text("mstodo").font(look.ty.big).color(pal.fg))
        .child(text(concat!("Version ", env!("CARGO_PKG_VERSION"))).font(look.ty.small).color(pal.muted))
        .child(line("by brilyyy"))
        .child(text("A native Microsoft To Do client written in Rust with Rune.").font(look.ty.body).color(pal.fg).wrap())
        .child(line("It uses the same service as the To Do web app. Not affiliated with or endorsed by Microsoft."))
        .child(line("License: MIT"));
    frame("about-dialog", look, None, 440., body)
}

fn confirm(state: &State, what: &Confirm, look: &Look) -> El {
    let warning = match what {
        Confirm::DeleteList(id) => state.store.folder(id).map(|folder| {
            format!(
                "“{}” and its tasks will be deleted. This can't be undone.",
                folder.name
            )
        }),
        Confirm::DeleteTask(_) => None,
    };
    let body = col()
        .w_full()
        .gap(12.)
        .child(title_row(what.title(), look))
        .child(
            text(warning.unwrap_or_else(|| "This can't be undone.".into()))
                .wrap()
                .font(look.ty.small)
                .color(look.pal.muted),
        )
        .child(
            row()
                .w_full()
                .gap(8.)
                .justify_end()
                .child(button("confirm-cancel", "Cancel (Esc)", look, act(close)))
                .child(
                    button(
                        "confirm-ok",
                        "Delete (Enter)",
                        look,
                        act(State::confirm_yes),
                    )
                    .autofocus()
                    .default_button(),
                ),
        );
    frame("confirm-dialog", look, None, 380., body)
}

/// The open dialog, if any.
pub fn open(state: &State, look: &Look) -> Option<El> {
    Some(match &state.dialog {
        Dialog::None => return None,
        Dialog::Palette => palette(state, look),
        Dialog::Pick(kind) => chooser(state, *kind, look),
        Dialog::Settings => settings(state, look),
        Dialog::Help => help(look),
        Dialog::About => about(look),
        Dialog::Confirm(what) => confirm(state, what, look),
    })
}

#[allow(dead_code)]
fn unused(look: &Look) -> El {
    icon_button(
        "x",
        crate::app::view::Icon::Close,
        "",
        look.pal.fg,
        look,
        act(close),
    )
}
