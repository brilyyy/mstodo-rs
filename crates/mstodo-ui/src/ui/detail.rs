//! The detail pane of the selected task.

use super::icons::icon;
use super::theme::Look;
use super::widgets::{act, checkbox, field, icon_button, link};
use crate::app::choices::Choice;
use crate::app::view::{DetailVm, Icon, Tone};
use crate::app::{Confirm, Dialog, State};
use mstodo_api::patch;
use rune::tok::radius;
use rune::{
    Cursor, Curve, Easing, El, PopupItem, PopupMenu, ScrollSpec, Spring, Transition, Tx, col, el,
    row, text, text_input,
};

fn reveal(element: El, x: f32, y: f32) -> El {
    element
        .transition(Transition::offset(x, y).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.20, Easing::EASE_OUT),
            Curve::tween(0.13, Easing::EASE_OUT),
        )
}

fn menu_of(choices: &[Choice]) -> PopupMenu {
    PopupMenu::new().items(
        choices
            .iter()
            .map(|c| PopupItem::new(c.id.clone(), c.label.clone())),
    )
}

/// A value that opens a menu of choices; a pick goes to `State::choose`.
fn dropdown(
    key: &'static str,
    task: &str,
    value: String,
    color: rune::Color,
    choices: Vec<Choice>,
    look: &Look,
) -> El {
    let task = task.to_string();
    link(
        key,
        value,
        color,
        look,
        move |_: &mut State, tx: &mut Tx| {
            let task = task.clone();
            tx.popup_menu(
                menu_of(&choices),
                key,
                move |s: &mut State, pick: Option<&str>, tx: &mut Tx| {
                    if let Some(id) = pick {
                        s.choose(&task, id);
                        super::fx::drain(s, tx);
                    }
                },
            );
        },
    )
}

fn toolbar(vm: &DetailVm, full: bool, look: &Look) -> El {
    let pal = look.pal;
    let mut bar = row()
        .w_full()
        .center_y()
        .gap(8.)
        .px(16.)
        .h(44.)
        .border_sides([0., 0., 1., 0.], pal.border);
    if full {
        bar = bar.child(icon_button(
            "back",
            Icon::ChevronLeft,
            &format!("Back to {}", vm.back_label),
            pal.fg,
            look,
            act(State::close_detail),
        ));
    }
    bar = bar
        .child(icon(Icon::List("folder"), 16., pal.tone(Tone::Info)))
        .child(
            text(vm.list.clone().unwrap_or_else(|| vm.back_label.clone()))
                .font(look.ty.small)
                .color(pal.muted)
                .truncate()
                .grow(1.)
                .shrink(),
        );
    if let Some(tag) = &vm.tag {
        bar = bar.child(
            text(tag.clone())
                .font(look.ty.small)
                .color(pal.tone(Tone::Accent))
                .truncate()
                .max_w(112.)
                .px(6.)
                .py(2.)
                .radius(4.)
                .fill(pal.active),
        );
    }
    if !full {
        bar = bar.child(icon_button(
            "close-detail",
            Icon::Close,
            "Close details",
            pal.muted,
            look,
            act(State::close_detail),
        ));
    }
    bar
}

fn actions(vm: &DetailVm, look: &Look) -> El {
    let pal = look.pal;
    let (done, important, today) = (vm.done, vm.important, vm.in_my_day);
    let (task, day, star) = (vm.id.clone(), vm.id.clone(), vm.id.clone());
    let gold = pal.tone(Tone::Warning);
    row()
        .w_full()
        .center_y()
        .gap(8.)
        .child(checkbox(
            "status",
            done,
            "Completed",
            look,
            act(move |s| s.set_completed(&task, !done)),
        ))
        .child(
            text(if done { "Completed" } else { "Open" })
                .font(look.ty.small)
                .color(if done { pal.tone(Tone::Ok) } else { pal.muted })
                .grow(1.)
                .truncate(),
        )
        .child(
            row()
                .key("my-day")
                .focus_ring(2., 1., pal.accent)
                .press_scale(0.94)
                .role("button")
                .label("My Day")
                .checked(today)
                .help(if today {
                    "Remove from My Day"
                } else {
                    "Add to My Day"
                })
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .center_y()
                .gap(6.)
                .px(10.)
                .h(28.)
                .radius(radius::SM)
                .fill(if today { gold.alpha(0.12) } else { pal.hover })
                .hover_fill(pal.active)
                .on_press(act(move |s| s.toggle_my_day(&day)))
                .child(icon(Icon::Sun, 16., if today { gold } else { pal.muted }))
                .child(text("My Day").font(look.ty.small).color(if today {
                    gold
                } else {
                    pal.muted
                })),
        )
        .child(
            icon_button(
                "important",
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
                if important { gold } else { pal.muted },
                look,
                act(move |s| s.edit_task(&star, patch::important(!important))),
            )
            .press_scale(0.82),
        )
}

fn schedule(state: &State, vm: &DetailVm, look: &Look) -> El {
    let pal = look.pal;
    let field_row = |glyph, label, value: El| {
        row()
            .w_full()
            .center_y()
            .gap(8.)
            .min_h(36.)
            .child(icon(glyph, 16., pal.muted))
            .child(
                text(label)
                    .font(look.ty.small)
                    .color(pal.muted)
                    .w(5.5 * look.ty.small.size),
            )
            .child(value.grow(1.).shrink().min_w(0.))
    };
    let due = text_input(&state.inputs.due, look.ty.body)
        .key("due")
        .label("Due date")
        .placeholder("YYYY-MM-DD", pal.muted)
        .color(pal.fg)
        .h(28.)
        .py(look.ty.input_padding(28.))
        .single_line()
        .px(8.)
        .radius(4.)
        .hover_fill(pal.hover)
        .focus_border(pal.accent)
        .on_edit(|s: &mut State| &mut s.inputs.due)
        .on_submit(act(State::submit_due));
    let menu = |key, value: &Option<String>, choices| {
        dropdown(
            key,
            &vm.id,
            value.clone().unwrap_or_else(|| "None".into()),
            if value.is_some() {
                pal.tone(Tone::Accent)
            } else {
                pal.muted
            },
            choices,
            look,
        )
        .justify_between()
        .gap(4.)
        .child(icon(Icon::ChevronRight, 14., pal.muted))
    };
    col()
        .w_full()
        .px(12.)
        .py(4.)
        .radius(radius::SM)
        .border(1., pal.border)
        .fill(pal.bg)
        .child(field_row(Icon::Calendar, "Due date", due))
        .child(field_row(
            Icon::Bell,
            "Reminder",
            menu("remind", &vm.reminder, state.reminder_choices(&vm.id)),
        ))
        .child(field_row(
            Icon::Refresh,
            "Repeat",
            menu("repeat", &vm.repeat, state.repeat_choices(&vm.id)),
        ))
}

fn steps(state: &State, vm: &DetailVm, look: &Look) -> El {
    let pal = look.pal;
    let total = vm.steps.len();
    let completed = vm.steps.iter().filter(|(_, _, done)| *done).count();
    let mut header = row()
        .w_full()
        .center_y()
        .gap(10.)
        .child(text("Steps").font(look.ty.title).color(pal.fg).grow(1.));
    if total > 0 {
        // Keep the fill mounted even at zero so reversing a check retargets the spring.
        const TRACK_WIDTH: f32 = 80.;
        let track = row()
            .w(TRACK_WIDTH)
            .h(4.)
            .radius(2.)
            .fill(pal.field_border)
            .child(
                el().h_full()
                    .key("step-progress")
                    .motion(Spring::new(0.28, 0.04))
                    .w(TRACK_WIDTH * completed as f32 / total as f32)
                    .radius(2.)
                    .fill(pal.accent),
            );
        header = header.child(track).child(
            text(format!("{completed}/{total}"))
                .key("step-count")
                .font(look.ty.small)
                .color(pal.muted),
        );
    }
    let mut list = col().w_full().gap(4.).child(header);
    for (id, subject, done) in &vm.steps {
        let (task, step, done) = (vm.id.clone(), id.clone(), *done);
        let mut label = text(subject.clone())
            .font(look.ty.body)
            .color(if done { pal.muted } else { pal.fg })
            .wrap_anywhere()
            .grow(1.)
            .shrink();
        if done {
            label = label.strike(0, subject.len(), None);
        }
        let toggle = move |s: &mut State| s.set_step(&task, &step, !done);
        list = list.child(
            row()
                .key(format!("step-{id}"))
                .transition(Transition::offset(0., 6.).combined(Transition::opacity()))
                .motion(Spring::new(0.22, 0.))
                .w_full()
                .center_y()
                .gap(8.)
                .py(2.)
                .radius(radius::SM)
                .cursor(Cursor::Pointer)
                .hover_fill(pal.hover)
                .on_press(act(toggle.clone()))
                .child(checkbox(
                    format!("check-{id}"),
                    done,
                    subject,
                    look,
                    act(toggle),
                ))
                .child(label),
        );
    }
    list.child(
        row()
            .w_full()
            .center_y()
            .pl(4.)
            .gap(4.)
            .child(icon(Icon::Plus, 16., pal.tone(Tone::Accent)))
            .child(field(
                "new-step",
                &state.inputs.new_step,
                "Add a step",
                look,
                |s| &mut s.inputs.new_step,
                act(State::add_step),
            )),
    )
}

pub fn detail(state: &State, vm: &DetailVm, full: bool, look: &Look) -> El {
    let pal = look.pal;
    let mut pane = col().key("detail").h_full().fill(pal.sidebar);
    pane = if full {
        pane.grow(1.).shrink().min_w(0.)
    } else {
        pane.w(super::layout::DETAIL_WIDTH)
            .border_sides([0., 0., 0., 1.], pal.border)
    };
    let title = text_input(&state.inputs.title, look.ty.big)
        .key("title")
        .wrap_anywhere()
        .focus_ring(2., 3., pal.accent)
        .label("Task name")
        .color(if vm.done { pal.muted } else { pal.fg })
        .w_full()
        .min_h(36.)
        .on_edit(|s: &mut State| &mut s.inputs.title)
        .on_submit(act(State::rename_task))
        .on_focus_change(|s: &mut State, focused: bool, tx: &mut Tx| {
            if !focused {
                s.flush_detail();
                super::fx::drain(s, tx);
            }
        });
    let note = col()
        .w_full()
        .gap(6.)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Note").font(look.ty.title).color(pal.fg))
                .child(link(
                    "save-note",
                    "Save".into(),
                    pal.tone(Tone::Accent),
                    look,
                    act(State::save_note),
                )),
        )
        .child(
            text_input(&state.inputs.note, look.ty.body)
                .key("note")
                .wrap_anywhere()
                .label("Note")
                .placeholder("Add a note…", pal.muted)
                .color(pal.fg)
                .return_inserts_newline(true)
                .w_full()
                .min_h(96.)
                .padding(12.)
                .fill(pal.bg)
                .radius(radius::SM)
                .border(1., pal.border)
                .focus_border(pal.accent)
                .on_edit(|s: &mut State| &mut s.inputs.note),
        );
    let content = col()
        .w_full()
        .padding(16.)
        .gap(16.)
        .child(col().w_full().gap(8.).child(title).child(actions(vm, look)))
        .child(reveal(schedule(state, vm, look).key("schedule"), 0., 6.))
        .child(reveal(steps(state, vm, look).key("steps"), 0., 10.))
        .child(reveal(note.key("notes"), 0., 14.));
    let id = vm.id.clone();
    let footer = row()
        .w_full()
        .px(16.)
        .h(44.)
        .center_y()
        .gap(8.)
        .border_sides([1., 0., 0., 0.], pal.border)
        .child(
            text(vm.created.clone())
                .font(look.ty.small)
                .color(pal.muted)
                .truncate()
                .grow(1.),
        )
        .child(icon_button(
            "delete-task",
            Icon::Delete,
            "Delete task",
            pal.tone(Tone::Danger),
            look,
            act(move |s| s.dialog = Dialog::Confirm(Confirm::DeleteTask(id.clone()))),
        ));
    reveal(pane, 24., 0.)
        .child(toolbar(vm, full, look))
        .child(
            col()
                .key("detail-scroll")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(content),
        )
        .child(footer)
}
