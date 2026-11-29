//! A task title as a row element: the `word:` prefix as a clickable badge, then the rest with
//! its tokens colored (`mstodo_core::highlight`). Display only; the stored title is untouched.

use crate::look::{hsla, over, rgb};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Theme, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use mstodo_core::contrast::{self, Rgb};
use mstodo_core::highlight::{self, Hue, Kind};
use std::ops::Range;

/// Badge tint at rest; hovered it is stronger, so text must read on that one.
const TINT: f32 = 0.15;
const TINT_HOVER: f32 = 0.3;

pub(crate) fn hue_color(hue: Hue, theme: &Theme) -> Hsla {
    match hue {
        Hue::Blue => theme.blue,
        Hue::Magenta => theme.magenta,
        Hue::Red => theme.red,
        Hue::Green => theme.green,
        Hue::Yellow => theme.yellow,
        Hue::Cyan => theme.cyan,
        Hue::Muted => theme.muted_foreground,
    }
}

/// `color` as text on a row (any of its states), moved toward the foreground until it reads
/// 4.5:1, also over its own `tint` when there is one. Themes' yellows do not on light rows.
pub(crate) fn legible(theme: &Theme, color: Hsla, tint: f32) -> Hsla {
    let rows = [theme.secondary, theme.list_hover, theme.list_active]
        .map(|row| over(row, theme.background));
    let c: Rgb = rgb(color);
    let backgrounds: Vec<Rgb> = rows
        .iter()
        .map(|row| [0, 1, 2].map(|i| row[i] * (1. - tint) + c[i] * tint))
        .collect();
    hsla(
        contrast::readable(c, rgb(theme.foreground), &backgrounds, 4.5),
        1.,
    )
}

fn badge(
    task_id: &str,
    label: &str,
    theme: &Theme,
    done: bool,
    on_badge: impl Fn(String, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base = if done {
        theme.muted_foreground
    } else {
        hue_color(highlight::hue(label), theme)
    };
    let text = legible(theme, base, TINT_HOVER);
    let key = label.to_ascii_lowercase();
    let tip = format!("Show only {key}: tasks");
    div()
        .id(SharedString::from(format!("badge-{task_id}")))
        .flex_none()
        .mt_0p5()
        .px_1p5()
        .rounded_sm()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .text_color(text)
        .bg(base.opacity(TINT))
        .hover(move |s| s.bg(base.opacity(TINT_HOVER)))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        // Stopped, or the row under the badge would take the click as its own.
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_badge(key.clone(), window, cx)
        })
        .child(label.to_string())
}

fn token_style(kind: Kind, theme: &Theme, done: bool) -> HighlightStyle {
    let color = |c: Hsla| {
        Some(if done {
            theme.muted_foreground
        } else {
            legible(theme, c, 0.)
        })
    };
    let mut style = HighlightStyle::default();
    match kind {
        Kind::Accent => style.color = color(theme.primary),
        Kind::Ticket => style.color = color(theme.yellow),
        Kind::Mono => style.color = color(theme.cyan),
        Kind::Url => {
            style.color = color(theme.cyan);
            style.underline = Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            });
        }
        Kind::Code => {
            style.color = Some(if done {
                theme.muted_foreground
            } else {
                theme.foreground
            });
            style.background_color = Some(theme.foreground.opacity(0.1));
        }
        Kind::Danger => {
            style.color = color(theme.danger);
            style.font_weight = Some(FontWeight::SEMIBOLD);
        }
        Kind::Warning => style.color = color(theme.warning),
    }
    style
}

/// The title cell of a task row. `on_badge` gets the lowercase prefix of a clicked badge.
pub fn title(
    task_id: &str,
    title: &str,
    done: bool,
    theme: &Theme,
    on_badge: impl Fn(String, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let parsed = highlight::parse(title);
    let highlights: Vec<_> = parsed
        .spans
        .iter()
        .map(|(range, kind)| (range.clone(), token_style(*kind, theme, done)))
        .collect();
    let mono: Vec<(Range<usize>, SharedString)> = parsed
        .spans
        .iter()
        .filter(|(_, kind)| !matches!(kind, Kind::Accent | Kind::Danger | Kind::Warning))
        .map(|(range, _)| (range.clone(), theme.mono_font_family.clone()))
        .collect();
    let (links, urls): (Vec<_>, Vec<_>) = parsed
        .spans
        .iter()
        .filter(|(_, kind)| *kind == Kind::Url)
        .map(|(range, _)| (range.clone(), parsed.rest[range.clone()].to_string()))
        .unzip();
    let text = StyledText::new(parsed.rest.to_string())
        .with_highlights(highlights)
        .with_font_family_overrides(mono);
    let text = if urls.is_empty() {
        text.into_any_element()
    } else {
        InteractiveText::new(SharedString::from(format!("title-{task_id}")), text)
            .on_click(links, move |at, _, cx| {
                cx.stop_propagation();
                cx.open_url(&urls[at]);
            })
            .into_any_element()
    };
    h_flex()
        .items_start()
        .gap_2()
        .when_some(parsed.prefix, |row, label| {
            row.child(badge(task_id, label, theme, done, on_badge))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(done, |d| {
                    d.line_through().text_color(theme.muted_foreground)
                })
                .child(text),
        )
        .into_any_element()
}
