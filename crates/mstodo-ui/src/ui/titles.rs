//! A task title: highlighted text and a separate clickable prefix for the metadata row
//! (`mstodo_core::highlight`). Display only; the stored title is untouched.

use super::theme::Look;
use super::widgets::act;
use crate::app::State;
use mstodo_core::highlight::{self, Kind};
use rune::{Color, Cursor, El, Span, rich, row, text};

const TINT: f32 = 0.15;
const TINT_HOVER: f32 = 0.3;

fn token_span(range: std::ops::Range<usize>, kind: Kind, look: &Look, done: bool) -> Span {
    let pal = &look.pal;
    let color = |c: Color| if done { pal.muted } else { pal.legible(c) };
    let span = Span::new(range.start, range.end);
    match kind {
        Kind::Accent => span.color(color(pal.accent)),
        Kind::Ticket => span.color(color(pal.hue(highlight::Hue::Yellow))),
        Kind::Mono => span.color(color(pal.hue(highlight::Hue::Cyan))).mono(),
        Kind::Url => span
            .color(color(pal.hue(highlight::Hue::Cyan)))
            .mono()
            .underline(color(pal.hue(highlight::Hue::Cyan))),
        Kind::Code => span
            .color(if done { pal.muted } else { pal.fg })
            .mono()
            .bg(pal.fg.alpha(0.1), 2.),
        Kind::Danger => span.color(color(pal.danger)).weight(600.),
        Kind::Warning => span.color(color(pal.warning)),
    }
}

fn badge(task_id: &str, label: &str, look: &Look, done: bool) -> El {
    let pal = &look.pal;
    let base = if done {
        pal.muted
    } else {
        pal.hue(highlight::hue(label))
    };
    let key = label.to_ascii_lowercase();
    row()
        .key(format!("badge-{task_id}"))
        .role("button")
        .label(format!("Show only {key}: tasks"))
        .help(format!("Show only {key}: tasks"))
        .cursor(Cursor::Pointer)
        .px(6.)
        .radius(4.)
        .fill(base.alpha(TINT))
        .hover_fill(base.alpha(TINT_HOVER))
        .on_press(act(move |s: &mut State| {
            s.prefix_filter = Some(key.clone())
        }))
        .child(
            text(label.to_string())
                .font(look.ty.small)
                .color(pal.legible(base)),
        )
}

/// The title cell of a task row.
pub fn title(task_id: &str, subject: &str, done: bool, look: &Look) -> (El, Option<El>) {
    let parsed = highlight::parse(subject);
    let mut spans: Vec<Span> = parsed
        .spans
        .iter()
        .map(|(range, kind)| token_span(range.clone(), *kind, look, done))
        .collect();
    let body_color = if done { look.pal.muted } else { look.pal.fg };
    let mut body = if spans.is_empty() {
        text(parsed.rest.to_string())
    } else {
        spans.sort_by_key(|s| s.start);
        rich(parsed.rest.to_string(), spans)
    }
    .font(look.ty.body)
    .color(body_color)
    .wrap_anywhere()
    .w_full();
    if done {
        body = body.strike(0, parsed.rest.len(), None);
    }
    let tag = parsed
        .prefix
        .map(|prefix| badge(task_id, prefix, look, done));
    (body, tag)
}
