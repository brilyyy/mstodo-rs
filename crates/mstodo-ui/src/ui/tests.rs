//! The real view driven headlessly: a press goes through the same handlers as on screen.

use super::view;
use crate::app::scenes::demo;
use crate::app::{Dialog, Jobs, State};
use mstodo_core::View;
use rune::{Env, Runtime};

fn window(state: State, size: (f32, f32)) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        view,
        size,
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("no element keyed {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn a_sidebar_row_opens_its_list() {
    let mut rt = window(demo(Jobs::manual()), (1200., 760.));
    press(&mut rt, "nav-work");
    assert_eq!(rt.state.view, View::Folder("work".into()));
    assert!(rt.find("task-t5").is_some(), "the list's tasks are shown");
    assert!(rt.find("task-t1").is_none());
}

#[test]
fn the_details_button_opens_the_pane_and_close_closes_it() {
    let mut rt = window(demo(Jobs::manual()), (1200., 760.));
    press(&mut rt, "detail-t1");
    assert_eq!(rt.state.selected.as_deref(), Some("t1"));
    assert!(rt.find("detail").is_some());
    press(&mut rt, "close-detail");
    assert!(rt.state.selected.is_none());
}

#[test]
fn completing_a_task_is_optimistic() {
    let mut rt = window(demo(Jobs::manual()), (1200., 760.));
    press(&mut rt, "done-t1");
    assert!(rt.state.store.task("t1").is_some_and(|t| t.is_completed()));
}

#[test]
fn settings_open_from_the_title_bar_and_choosers_return_to_them() {
    let mut rt = window(demo(Jobs::manual()), (1200., 760.));
    press(&mut rt, "settings");
    assert_eq!(rt.state.dialog, Dialog::Settings);
    press(&mut rt, "setting-Updates");
    assert!(matches!(rt.state.dialog, Dialog::Pick(_)));
    press(&mut rt, "pick-back");
    assert_eq!(rt.state.dialog, Dialog::Settings);
}

#[test]
fn the_narrow_layout_has_a_drawer_instead_of_a_sidebar() {
    let mut rt = window(demo(Jobs::manual()), (420., 760.));
    assert!(rt.find("sidebar").is_none());
    press(&mut rt, "lists");
    assert!(rt.state.drawer_open);
    assert!(rt.find("sidebar").is_some());
}

#[test]
fn wrapped_titles_fit_above_metadata_inside_each_row() {
    for width in [360., 640., 1040.] {
        let mut state = demo(Jobs::manual());
        if width == 1040. {
            state.select_task("t1");
        }
        let elements = window(state, (width, 760.)).elements();
        for (id, title, metadata) in [
            ("t1", "migrate the GUI", "1 of 2"),
            ("t2", "Reply to ticket", "Overdue"),
        ] {
            let key = format!("task-{id}");
            let row = elements
                .iter()
                .find(|e| e.key.as_ref() == Some(&key))
                .unwrap();
            let bounds = |prefix: &str| {
                elements
                    .iter()
                    .find(|e| e.text.as_deref().is_some_and(|t| t.starts_with(prefix)))
                    .unwrap()
                    .rect
            };
            let [_, y, _, h] = bounds(title);
            let [_, my, _, mh] = bounds(metadata);
            assert!(
                y + h <= my + 0.5,
                "{key} title overlaps metadata at {width}"
            );
            assert!(
                my + mh <= row.rect[1] + row.rect[3] + 0.5,
                "{key} overflows at {width}"
            );
        }
    }
}

#[test]
fn overlays_fit_the_minimum_window() {
    let size = mstodo_core::window_state::MIN_SIZE;
    for dialog in [
        Dialog::Settings,
        Dialog::Help,
        Dialog::Palette,
        Dialog::About,
        Dialog::None,
    ] {
        let mut state = demo(Jobs::manual());
        state.dialog = dialog;
        let role = if matches!(state.dialog, Dialog::None) {
            state.toast("Saving the task failed: no connection");
            "alert"
        } else {
            "dialog"
        };
        let elements = window(state, size).elements();
        let overlay = elements.iter().find(|e| e.role == role).unwrap();
        let [x, y, w, h] = overlay.rect;
        assert!(
            x >= 0. && y >= 0. && x + w <= size.0 && y + h <= size.1,
            "{:?} {:?}",
            overlay.key,
            overlay.rect
        );
    }
}

#[test]
fn detail_actions_and_step_progress_follow_the_selected_task() {
    let mut state = demo(Jobs::manual());
    state.select_task("t1");
    let mut rt = window(state, (1200., 760.));
    let progress = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("step-count"))
            .unwrap()
            .text
            .unwrap()
    };
    assert_eq!(progress(&rt), "1/2");
    press(&mut rt, "check-s2");
    assert_eq!(progress(&rt), "2/2");
    press(&mut rt, "step-s2");
    assert_eq!(progress(&rt), "1/2");
    press(&mut rt, "important");
    assert!(!rt.state.detail_vm().unwrap().important);
    press(&mut rt, "status");
    assert!(rt.state.store.task("t1").unwrap().is_completed());
}

#[test]
fn compact_detail_keeps_navigation_and_delete_visible() {
    let mut state = demo(Jobs::manual());
    state.select_task("t1");
    state.inputs.note.replace_text("Long note\n".repeat(100));
    let mut rt = window(state, mstodo_core::window_state::MIN_SIZE);
    rt.try_click("delete-task").unwrap();
    assert!(matches!(rt.state.dialog, Dialog::Confirm(_)));
    rt.try_click("confirm-cancel").unwrap();
    rt.try_click("back").unwrap();
    assert!(rt.state.selected.is_none());
}

#[test]
fn keyboard_detail_flow() {
    use rune::{Key, KeyEvent, Mods};
    // Runtime exposes element preview handlers, while App installs the same handler at capture.
    let mut state = demo(Jobs::manual());
    state.cursor = Some("t1".into());
    let mut rt = Runtime::new(
        state,
        |s, cx| {
            rune::el()
                .w_full()
                .h_full()
                .on_key_preview(super::hooks::on_key)
                .child(view(s, cx))
        },
        (360., 480.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    rt.update(|_, tx| tx.focus("root", false));
    rt.frame(0.);
    fn send(rt: &mut Runtime<State>, key: Key, shift: bool) {
        rt.key(KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::default()
            },
        });
        rt.frame(1. / 60.);
    }
    let focus = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key)
    };
    send(&mut rt, Key::Enter, false);
    assert_eq!(rt.state.selected.as_deref(), Some("t1"));
    send(&mut rt, Key::Text("n".into()), false);
    assert_eq!(focus(&rt).as_deref(), Some("note"));
    send(&mut rt, Key::Text("j".into()), false);
    assert_eq!(rt.state.inputs.note.text, "j");
    rt.key(KeyEvent {
        key: Key::Command('s'),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    });
    rt.frame(1. / 60.);
    let body = rt.state.store.task("t1").unwrap().body.as_ref().unwrap();
    assert_eq!(mstodo_core::note::body_text(body), "j");
    send(&mut rt, Key::Tab, true);
    assert_eq!(focus(&rt).as_deref(), Some("new-step"));
    send(&mut rt, Key::Tab, true);
    assert_eq!(focus(&rt).as_deref(), Some("check-s2"));
    send(&mut rt, Key::Enter, false);
    assert!(rt.state.detail_vm().unwrap().steps[1].2);
    send(&mut rt, Key::Text(" ".into()), false);
    assert!(!rt.state.detail_vm().unwrap().steps[1].2);
    send(&mut rt, Key::Tab, false);
    send(&mut rt, Key::Escape, false);
    send(&mut rt, Key::Text("j".into()), false);
    assert_eq!(rt.state.selected.as_deref(), Some("t2"));
    send(&mut rt, Key::Escape, false);
    assert!(rt.state.selected.is_none());
}

#[test]
fn detail_motion_settles_and_respects_reduced_motion() {
    for reduced in [false, true] {
        let mut rt = window(demo(Jobs::manual()), (1200., 760.));
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.);
        rt.update(|s, _| s.select_task("t1"));
        let mut moving = false;
        for _ in 0..30 {
            rt.frame(1. / 60.);
            let pane = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("detail"))
                .unwrap();
            moving |= (pane.rect[0] - pane.target[0]).abs() > 0.5;
        }
        assert_eq!(moving, !reduced);
        let pane = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("detail"))
            .unwrap();
        assert_eq!(pane.rect, pane.target);
        assert_eq!(pane.opacity, 1.);
    }
}

#[test]
fn delete_targets_only_custom_lists_in_lists_mode() {
    use crate::app::Confirm;
    use rune::{Key, KeyEvent, Mods};
    let mut state = demo(Jobs::manual());
    let key = |key| KeyEvent {
        key,
        mods: Mods::default(),
    };
    let delete = key(Key::Delete);
    state.on_key(&key(Key::Text("h".into())), false);
    for view in [View::MyDay, View::Folder("inbox".into())] {
        state.select_view(view);
        state.cursor = Some("t1".into());
        state.on_key(&delete, false);
        assert_eq!(state.dialog, Dialog::None);
    }
    state.select_view(View::Folder("work".into()));
    state.cursor = Some("t5".into());
    assert!(!state.on_key(&delete, true));
    let d = key(Key::Text("d".into()));
    state.on_key(&d, false);
    assert_eq!(state.dialog, Dialog::None);
    state.on_key(&d, false);
    let confirm = Dialog::Confirm(Confirm::DeleteList("work".into()));
    assert_eq!(state.dialog, confirm);
    let mut rt = window(state, (360., 480.));
    rt.try_click("confirm-cancel").unwrap();
    rt.state.on_key(&delete, false);
    assert_eq!(rt.state.dialog, confirm);
    rt.state.dialog = Dialog::None;
    rt.state.on_key(&key(Key::Text("l".into())), false);
    rt.state.on_key(&delete, false);
    assert_eq!(
        rt.state.dialog,
        Dialog::Confirm(Confirm::DeleteTask("t5".into()))
    );
}

#[test]
fn delete_dialog_accepts_enter_and_cancels_on_escape() {
    use crate::app::Confirm;
    use rune::{Key, KeyEvent, Mods};
    for action in [
        Confirm::DeleteTask("t1".into()),
        Confirm::DeleteList("work".into()),
    ] {
        for key in [Key::Escape, Key::Enter] {
            let mut state = demo(Jobs::manual());
            state.dialog = Dialog::Confirm(action.clone());
            let mut rt = window(state, (360., 480.));
            let cancel = key == Key::Escape;
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(0.);
            assert_eq!(rt.state.dialog, Dialog::None);
            assert_eq!(rt.state.outbox_len(), usize::from(!cancel));
            let exists = match &action {
                Confirm::DeleteTask(id) => rt.state.store.task(id).is_some(),
                Confirm::DeleteList(id) => rt.state.store.folder(id).is_some(),
            };
            assert_eq!(exists, cancel);
        }
    }
}

#[test]
fn prefix_below_a_wrapped_title_still_filters_without_metadata() {
    let mut state = demo(Jobs::manual());
    state.select_view(View::Folder("work".into()));
    let mut task = state.store.task("t6").unwrap().clone();
    task.subject = "feat: UI bikin opponent sendiri + portrait untuk opponent custom".into();
    state.store.upsert_task(task);
    let mut rt = window(state, (420., 760.));
    let elements = rt.elements();
    let [x, y, _, h] = elements
        .iter()
        .find(|e| e.text.as_deref().is_some_and(|t| t.starts_with("UI bikin")))
        .unwrap()
        .rect;
    let badge = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("badge-t6"))
        .unwrap();
    assert_eq!(badge.rect[0], x);
    assert!(badge.rect[1] >= y + h);
    press(&mut rt, "badge-t6");
    assert_eq!(rt.state.prefix_filter.as_deref(), Some("feat"));
    assert!(rt.find("task-t5").is_none());
}

#[test]
fn unbroken_task_names_wrap_before_the_star() {
    let name = "winning_and_fouling_nine_ball_shots_leave_no_cue_ball";
    for subject in [name.to_string(), format!("`{name}`")] {
        let mut state = demo(Jobs::manual());
        state.select_view(View::Folder("work".into()));
        let mut task = state.store.task("t5").unwrap().clone();
        task.subject = format!("ci: {subject}");
        state.store.upsert_task(task);
        let elements = window(state, (420., 760.)).elements();
        let title = elements
            .iter()
            .find(|e| e.text.as_deref() == Some(subject.as_str()))
            .unwrap();
        let rect = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .rect
        };
        let [x, y, w, h] = title.rect;
        assert!(h > 2. * rect("badge-t5")[3], "expected multiple lines");
        assert!(x + w <= rect("star-t5")[0]);
        assert!(y + h <= rect("badge-t5")[1]);
    }
}

#[test]
fn detail_editors_wrap_identifiers_without_changing_the_text() {
    let name = "winning_and_fouling_nine_ball_shots_leave_no_cue_ball_after_the_final_shot";
    for width in [360., 572., 1200.] {
        let mut state = demo(Jobs::manual());
        state.select_task("t1");
        state.inputs.title.replace_text(name);
        state.inputs.note.replace_text(name);
        let rt = window(state, (width, 900.));
        for key in ["title", "note"] {
            assert!(
                rt.text_line(key, 0).unwrap().next.is_some(),
                "{key} at {width}"
            );
        }
        assert_eq!(rt.state.inputs.title.text, name);
        assert_eq!(rt.state.inputs.note.text, name);
    }
}

#[test]
fn list_headers_leave_space_above_the_task_counts() {
    for view in [
        View::MyDay,
        View::Important,
        View::Planned,
        View::Folder("inbox".into()),
        View::Folder("work".into()),
    ] {
        let mut state = demo(Jobs::manual());
        state.select_view(view);
        let vm = state.main_vm();
        let elements = window(state, (360., 480.)).elements();
        let title = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("list-name") || e.text.as_ref() == Some(&vm.title))
            .unwrap();
        let counts = elements
            .iter()
            .find(|e| e.text.as_ref() == Some(&vm.subtitle))
            .unwrap();
        assert!(
            counts.rect[1] >= title.rect[1] + title.rect[3] + 5.,
            "{}",
            vm.title
        );
    }
}
