//! The main column: header, new-task field, sections of rows, empty states.

use super::icons::icon;
use super::theme::Look;
use super::titles;
use super::widgets::{act, button, checkbox, field, icon_button};
use crate::app::view::{Empty, Icon, MainVm, SectionVm, TaskRow};
use crate::app::{Confirm, Dialog, State};
use mstodo_api::patch;
use rune::tok::radius;
use rune::{Cursor, El, ScrollSpec, Span, col, el, rich, row, text};

/// The line under a title, one run of text with a colour per piece (a row of texts measures short).
fn meta_line(task: &TaskRow, look: &Look) -> El {
    let mut joined = String::new();
    let mut spans = Vec::new();
    for (i, (piece, tone)) in task.meta.iter().enumerate() {
        if i > 0 {
            joined.push_str(" · ");
        }
        let start = joined.len();
        joined.push_str(piece);
        spans.push(Span::new(start, joined.len()).color(look.pal.tone(*tone)));
    }
    rich(joined, spans)
        .font(look.ty.small)
        .color(look.pal.muted)
        .wrap_anywhere()
}

fn task_row(task: &TaskRow, narrow: bool, look: &Look) -> El {
    let pal = &look.pal;
    let id = task.id.clone();
    let ring = if task.cursor {
        pal.accent
    } else if task.selected {
        pal.legible(pal.accent)
    } else if narrow {
        pal.border
    } else {
        rune::Color::TRANSPARENT
    };
    let number_color = if task.selected {
        pal.legible(pal.accent)
    } else {
        pal.muted
    };
    let (done_id, star_id, detail_id, press_id) = (id.clone(), id.clone(), id.clone(), id.clone());
    let (done, important, selected) = (task.done, task.important, task.selected);
    let (title, tag) = titles::title(&id, &task.subject, done, look);
    let mut body = col().grow(1.).shrink().min_w(0.).gap(3.).child(title);
    if tag.is_some() || !task.meta.is_empty() {
        let mut details = row().w_full().items_start().gap(8.);
        if let Some(tag) = tag {
            details = details.child(tag);
        }
        if !task.meta.is_empty() {
            details = details.child(meta_line(task, look).grow(1.).shrink());
        }
        body = body.child(details);
    }
    let star = icon_button(
        format!("star-{id}"),
        if important {
            Icon::StarFill
        } else {
            Icon::Star
        },
        if important {
            "Remove importance"
        } else {
            "Mark as important"
        },
        if important {
            pal.legible(pal.warning)
        } else {
            pal.muted
        },
        look,
        act(move |s: &mut State| s.edit_task(&star_id, patch::important(!important))),
    );
    let detail = icon_button(
        format!("detail-{id}"),
        Icon::ChevronRight,
        if selected { "Close details" } else { "Details" },
        if selected {
            pal.legible(pal.accent)
        } else {
            pal.muted
        },
        look,
        act(move |s: &mut State| s.toggle_detail(&detail_id)),
    );
    row()
        .key(format!("task-{id}"))
        .w_full()
        .gap(10.)
        .px(8.)
        .py(if narrow { 10. } else { 6. })
        .center_y()
        .radius(radius::SM)
        .border(1., ring)
        .fill(if selected {
            pal.active
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(pal.hover)
        .cursor(Cursor::Pointer)
        .on_press(act(move |s: &mut State| {
            if s.selected.is_some() && s.selected.as_ref() != Some(&press_id) {
                s.select_task(&press_id);
            } else {
                s.cursor = Some(press_id.clone());
            }
        }))
        .child(
            el().w(22.).child(
                text(format!("{:02}", task.number))
                    .font(look.ty.small)
                    .color(number_color),
            ),
        )
        .child(checkbox(
            format!("done-{id}"),
            done,
            &format!("Done: {}", task.subject),
            look,
            act(move |s: &mut State| s.set_completed(&done_id, !done)),
        ))
        .child(body)
        .child(star)
        .child(detail)
}

fn section(
    vm: &SectionVm,
    narrow: bool,
    look: &Look,
    toggle: fn(&mut State) -> &mut bool,
) -> Vec<El> {
    if vm.rows.is_empty() {
        return Vec::new();
    }
    let header = row()
        .key(format!("section-{}", vm.label))
        .role("button")
        .label(vm.label.to_string())
        .w_full()
        .px(8.)
        .py(4.)
        .gap(8.)
        .radius(radius::SM)
        .cursor(Cursor::Pointer)
        .hover_fill(look.pal.hover)
        .on_press(act(move |s: &mut State| {
            let flag = toggle(s);
            *flag = !*flag;
        }))
        .child(
            text(if vm.expanded { "▾" } else { "▸" })
                .font(look.ty.small)
                .color(look.pal.muted),
        )
        .child(
            text(format!("{} ({})", vm.label, vm.rows.len()))
                .font(look.ty.small)
                .color(look.pal.muted),
        );
    let mut out = vec![header];
    if vm.expanded {
        out.extend(vm.rows.iter().map(|r| task_row(r, narrow, look)));
    }
    out
}

fn empty(vm: &Empty, can_add: bool, look: &Look) -> El {
    let _ = can_add;
    let (title, detail, retry) = match vm {
        Empty::Loading => ("Loading your lists…".to_string(), String::new(), false),
        Empty::Failed(e) => ("Couldn't load your tasks".to_string(), e.clone(), true),
        Empty::Nothing { title, hint } => (title.clone(), hint.clone(), false),
    };
    let mut c = col()
        .w_full()
        .py(32.)
        .px(16.)
        .gap(8.)
        .items_center()
        .child(text(title).font(look.ty.title).color(look.pal.fg));
    if !detail.is_empty() {
        c = c.child(
            text(detail)
                .font(look.ty.small)
                .color(look.pal.muted)
                .wrap(),
        );
    }
    if retry {
        c = c.child(button("retry", "Try again", look, act(State::sync)));
    }
    c
}

fn header(vm: &MainVm, state: &State, look: &Look) -> El {
    let pal = &look.pal;
    let title = if vm.editable_list.is_some() {
        rune::text_input(&state.inputs.list_name, look.ty.big)
            .key("list-name")
            .label("List name")
            .color(pal.fg)
            .grow(1.)
            .single_line()
            .h((look.ty.big.size * 1.25).ceil())
            .on_edit(|s: &mut State| &mut s.inputs.list_name)
            .on_submit(act(State::rename_list))
    } else {
        text(vm.title.clone())
            .font(look.ty.big)
            .color(pal.legible(pal.accent))
    };
    let mut head = row()
        .w_full()
        .gap(10.)
        .center_y()
        .child(icon(vm.icon, 24., pal.legible(pal.hue(vm.hue))))
        .child(title);
    if let Some(list) = &vm.editable_list {
        let list = list.clone();
        head = head.child(icon_button(
            "delete-list",
            Icon::Delete,
            "Delete list",
            pal.muted,
            look,
            act(move |s: &mut State| s.dialog = Dialog::Confirm(Confirm::DeleteList(list.clone()))),
        ));
    }
    col().w_full().gap(6.).child(head).child(
        text(vm.subtitle.clone())
            .font(look.ty.small)
            .color(pal.muted)
            .wrap(),
    )
}

pub fn main_column(state: &State, vm: &MainVm, narrow: bool, look: &Look) -> El {
    let pal = &look.pal;
    let prompt = || {
        row()
            .w_full()
            .px(4.)
            .gap(4.)
            .center_y()
            .radius(radius::SM)
            .border(
                1.,
                if narrow {
                    pal.legible(pal.accent)
                } else {
                    pal.field_border
                },
            )
            .child(text(">").font(look.ty.title).color(pal.legible(pal.accent)))
            .child(field(
                "new-task",
                &state.inputs.new_task,
                "add a task",
                look,
                |s| &mut s.inputs.new_task,
                act(State::add_task),
            ))
    };
    let mut rows = col().key("rows").w_full().gap(4.);
    for el in section(&vm.open, narrow, look, |s| &mut s.open_expanded) {
        rows = rows.child(el);
    }
    for el in section(&vm.done, narrow, look, |s| &mut s.done_expanded) {
        rows = rows.child(el);
    }
    if let Some(e) = &vm.empty {
        rows = rows.child(empty(e, vm.can_add, look));
    }
    let mut column = col()
        .key("main")
        .grow(1.)
        .shrink()
        .h_full()
        .min_w(0.)
        .padding(if narrow { 12. } else { 16. })
        .gap(12.)
        .child(header(vm, state, look));
    if let Some(key) = &vm.prefix_filter {
        column = column.child(row().child(button(
            "clear-filter",
            &format!("✕ {key}:"),
            look,
            act(|s: &mut State| s.prefix_filter = None),
        )));
    }
    if vm.can_add && !narrow {
        column = column.child(prompt());
    }
    column = column.child(
        col()
            .key("rows-viewport")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(rows),
    );
    if vm.can_add && narrow {
        column = column.child(prompt());
    }
    column
}
