//! The few controls every view shares: buttons, icon buttons, checkboxes, text fields, key caps.

use super::fx;
use super::icons::icon;
use super::theme::Look;
use crate::app::State;
use crate::app::view::Icon;
use rune::tok::radius;
use rune::{Color, Cursor, El, TextEdit, Tx, el, row, text, text_input};

/// A handler that runs `f` on the state, then applies what it asked of the window.
pub fn act(f: impl Fn(&mut State) + 'static) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |state, tx| {
        f(state);
        fx::drain(state, tx);
    }
}

/// A flat button: label, hover fill, optional tooltip.
pub fn button(
    key: impl Into<String>,
    label: &str,
    look: &Look,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .focus_ring(2., 1., look.pal.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(28.)
        .px(10.)
        .center()
        .radius(radius::SM)
        .border(1., look.pal.border)
        .hover_fill(look.pal.hover)
        .press_fill(look.pal.active)
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(look.ty.small)
                .color(look.pal.fg),
        )
}

/// A square button holding one icon.
pub fn icon_button(
    key: impl Into<String>,
    glyph: Icon,
    label: &str,
    color: Color,
    look: &Look,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .focus_ring(2., 1., look.pal.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(28., 28.)
        .center()
        .radius(radius::SM)
        .hover_fill(look.pal.hover)
        .press_fill(look.pal.active)
        .on_press(on_press)
        .child(icon(glyph, 16., color))
}

/// A text-only button in a color (the detail pane's values): plain until hovered.
pub fn link(
    key: impl Into<String>,
    label: String,
    color: Color,
    look: &Look,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(label.clone())
        .focusable(true)
        .focus_ring(2., 1., look.pal.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .px(8.)
        .h(24.)
        .center_y()
        .radius(radius::SM)
        .hover_fill(look.pal.hover)
        .on_press(on_press)
        .child(
            text(label)
                .font(look.ty.body)
                .color(color)
                .truncate()
                .shrink(),
        )
}

pub fn checkbox(
    key: impl Into<String>,
    checked: bool,
    label: &str,
    look: &Look,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let pal = look.pal;
    let boxed = el()
        .size(18., 18.)
        .radius(4.)
        .center()
        .border(1.5, if checked { pal.accent } else { pal.muted })
        .fill(if checked {
            pal.accent
        } else {
            Color::TRANSPARENT
        })
        .child(if checked {
            check_mark(pal.accent_fg)
        } else {
            el()
        });
    el().key(key.into())
        .role("checkbox")
        .label(label.to_string())
        .checked(checked)
        .focusable(true)
        .focus_ring(2., 1., look.pal.accent)
        .cursor(Cursor::Pointer)
        .press_on_return()
        .size(24., 24.)
        .center()
        .on_press(on_press)
        .child(boxed)
}

fn check_mark(color: Color) -> El {
    use rune::{LineCap, Shape, canvas};
    canvas(
        Shape::new()
            .view_box(24., 24.)
            .stroke_svg("M5 12l5 5L20 7", 3., LineCap::Round, color),
    )
    .key("tick")
    .transition(rune::Transition::scale(0.55).combined(rune::Transition::opacity()))
    .motion(rune::Spring::new(0.19, 0.12))
    .size(12., 12.)
}

/// A one-line text field. `edit` picks the field from the state; `submit` runs on Enter.
pub fn field(
    key: &'static str,
    value: &TextEdit,
    placeholder: &str,
    look: &Look,
    edit: fn(&mut State) -> &mut TextEdit,
    submit: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    text_input(value, look.ty.body)
        .single_line()
        .key(key)
        .label(placeholder.to_string())
        .placeholder(placeholder, look.pal.muted)
        .color(look.pal.fg)
        .grow(1.)
        .h(32.)
        .py(look.ty.input_padding(32.))
        .px(8.)
        .radius(radius::SM)
        .focus_border(look.pal.accent)
        .on_edit(edit)
        .on_submit(submit)
}

/// A key cap in the help dialog and the palette's hints.
pub fn key_cap(label: &str, look: &Look) -> El {
    row()
        .px(6.)
        .radius(4.)
        .border(1., look.pal.border)
        .fill(look.pal.hover)
        .child(
            text(label.to_string())
                .font(look.ty.small)
                .color(look.pal.fg),
        )
}
