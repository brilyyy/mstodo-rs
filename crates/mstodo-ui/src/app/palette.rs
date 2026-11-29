//! The command palette (Ctrl+K, `:`): jump to a list or run an action on the task under the cursor.
//! Also the update check, which the palette and startup run.

use super::*;
use gpui_kit::component::Theme;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use std::rc::Rc;

type Run = Rc<dyn Fn(&mut TodoApp, &mut Window, &mut Context<TodoApp>)>;

/// One row of the palette: icon, label (also what the search matches), key hint, what it does.
struct Entry {
    icon: Option<Icon>,
    label: String,
    hint: &'static str,
    run: Run,
}

fn entry(
    icon: impl Into<Option<Icon>>,
    label: impl Into<String>,
    hint: &'static str,
    run: Run,
) -> Entry {
    Entry {
        icon: icon.into(),
        label: label.into(),
        hint,
        run,
    }
}

type Group = (&'static str, Vec<Entry>);

fn act(action: impl Action) -> Run {
    // The palette's dialog is outside the app's element tree, so the action goes out once the app
    // has focus again.
    Rc::new(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

impl TodoApp {
    fn edit_run(id: &str, body: Value) -> Run {
        let id = id.to_string();
        Rc::new(move |app, _, cx| app.edit_task(&id, body.clone(), cx))
    }

    fn palette_groups(&self, theme: &Theme) -> Vec<Group> {
        let lists = self
            .store
            .nav_views()
            .into_iter()
            .enumerate()
            .map(|(n, view)| {
                let icon = self.view_icon(&view, theme);
                let hint = [
                    "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7", "Ctrl+8",
                    "Ctrl+9",
                ]
                .get(n)
                .copied()
                .unwrap_or("");
                entry(icon, self.title_of(&view), hint, act(keys::GoView(n)))
            })
            .collect();
        let mut groups = vec![("Go to", lists)];

        if let Some(task) = self
            .cursor_task()
            .or_else(|| self.selected.as_deref().and_then(|id| self.store.task(id)))
        {
            let id = task.id.as_str();
            let now = now_local();
            let tz = now.time_zone().clone();
            let today = now.date();
            let due_or_today = time::due_date(task).unwrap_or(today);
            let done = if task.is_completed() {
                "Reopen"
            } else {
                "Mark done"
            };
            let star = if task.is_important() {
                "Unstar"
            } else {
                "Star"
            };
            let mut items = vec![
                entry(
                    Icon::from(IconName::CircleCheck),
                    done,
                    "x",
                    act(keys::ToggleDone),
                ),
                entry(
                    Icon::from(IconName::Star),
                    star,
                    "s",
                    act(keys::ToggleImportant),
                ),
                entry(
                    Icon::from(IconName::Sun),
                    "My Day on / off",
                    "t",
                    act(keys::ToggleMyDay),
                ),
                entry(None, "Rename", "e", act(keys::Rename)),
                entry(
                    Icon::from(IconName::Delete),
                    "Delete",
                    "dd",
                    act(keys::DeleteTask),
                ),
            ];
            let days = [
                ("today", Some(today)),
                ("tomorrow", today.tomorrow().ok()),
                ("next Monday", today.nth_weekday(1, Weekday::Monday).ok()),
            ];
            for (i, (label, day)) in days.into_iter().enumerate() {
                if let Some(day) = day {
                    let set = Self::edit_run(id, patch::due(day, &tz));
                    let hint = if i == 0 { "D" } else { "" };
                    items.push(entry(
                        Icon::from(IconName::Calendar),
                        format!("Due {label}"),
                        hint,
                        set,
                    ));
                }
            }
            if time::due_date(task).is_some() {
                let clear = Self::edit_run(id, patch::clear_due());
                items.push(entry(
                    Icon::from(IconName::Calendar),
                    "Due: clear",
                    "",
                    clear,
                ));
            }
            for (i, (label, at)) in reminder_presets().into_iter().enumerate() {
                let hint = if i == 0 { "r" } else { "" };
                let set = Self::edit_run(id, patch::reminder(at));
                items.push(entry(
                    Icon::from(IconName::Bell),
                    format!("Remind {}{}", label[..1].to_lowercase(), &label[1..]),
                    hint,
                    set,
                ));
            }
            if time::reminder_at(task).is_some() {
                let off = Self::edit_run(id, patch::reminder_off());
                items.push(entry(Icon::from(IconName::Bell), "Remind: off", "", off));
            }
            for (i, kind) in ["Daily", "Weekdays", "Weekly", "Monthly", "Yearly"]
                .into_iter()
                .enumerate()
            {
                let hint = if i == 0 { "R" } else { "" };
                let set = Self::edit_run(id, patch::recurrence(kind, due_or_today, &tz));
                items.push(entry(
                    Icon::from(IconName::RefreshCw),
                    format!("Repeat {}", kind.to_lowercase()),
                    hint,
                    set,
                ));
            }
            if task.recurrence_type().is_some() {
                let off = Self::edit_run(id, patch::clear_recurrence());
                items.push(entry(
                    Icon::from(IconName::RefreshCw),
                    "Repeat: never",
                    "",
                    off,
                ));
            }
            groups.push(("Task", items));
        }

        let check: Run = Rc::new(
            |app: &mut TodoApp, _: &mut Window, cx: &mut Context<TodoApp>| {
                app.check_update(true, cx)
            },
        );
        let app = vec![
            entry(
                Icon::from(IconName::Plus),
                "New task",
                "o",
                act(keys::NewTask),
            ),
            entry(
                Icon::from(IconName::Plus),
                "New list",
                "Ctrl+L",
                act(keys::NewList),
            ),
            entry(
                Icon::from(IconName::RefreshCw),
                "Sync now",
                "Ctrl+R",
                act(keys::SyncNow),
            ),
            entry(
                Icon::from(IconName::Settings),
                "Settings",
                "Ctrl+,",
                act(keys::ShowSettings),
            ),
            entry(
                Icon::from(IconName::Info),
                "Keyboard shortcuts",
                "?",
                act(keys::ShowHelp),
            ),
            entry(Icon::from(IconName::Info), "Check for updates", "", check),
            entry(None, "Quit", "Ctrl+Q", act(keys::Quit)),
        ];
        groups.push(("App", app));
        groups
    }

    pub(super) fn show_palette(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let groups = Rc::new(self.palette_groups(cx.theme()));
        let state = cx.new(|cx| CommandState::new(window, cx));
        state.update(cx, |s, cx| s.set_query(query, window, cx));
        let this = cx.entity();
        let focus = state.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let (groups, this) = (groups.clone(), this.clone());
            let t = cx.theme();
            let (muted, border, cap_bg) = (t.muted_foreground, t.border, t.secondary);
            let row = move |e: &Entry| {
                let (icon, label, hint) = (e.icon.clone(), e.label.clone(), e.hint);
                CommandItem::new().label(label.clone()).child(move |_, _| {
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(16.))
                                .flex_none()
                                .text_color(muted)
                                .children(icon.clone().map(|i| i.small())),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                        .when(!hint.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .px_1p5()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(border)
                                    .bg(cap_bg)
                                    .text_xs()
                                    .text_color(muted)
                                    .child(hint),
                            )
                        })
                })
            };
            let command = groups.iter().fold(
                Command::new(&state)
                    .placeholder("Go to a list or run a command…")
                    .bordered(false)
                    .max_h(window.viewport_size().height * 0.6),
                |command, (heading, items)| {
                    command.group(
                        CommandGroup::new()
                            .label(*heading)
                            .items(items.iter().map(row)),
                    )
                },
            );
            dialog
                .close_button(false)
                .margin_top(px(56.))
                .width(px(560.))
                .max_w(dialog_max_width(window))
                .child(
                    div()
                        .text_size(px(14.))
                        .child(command.on_confirm(move |at, window, cx| {
                            let Some(e) = groups
                                .get(at.section)
                                .and_then(|(_, items)| items.get(at.row))
                            else {
                                return;
                            };
                            let run = e.run.clone();
                            window.close_dialog(cx);
                            this.update(cx, |app, cx| {
                                app.focus.focus(window, cx);
                                run(app, window, cx);
                            });
                        })),
                )
        });
        // The dialog takes focus as it opens; the search field wants it.
        window.defer(cx, move |window, cx| {
            focus.update(cx, |s, cx| s.focus(window, cx));
        });
    }

    /// Ask GitHub for the latest release; `manual` also says when there is nothing new.
    pub(super) fn check_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { update::latest() })
                .await;
            this.update(cx, |app, cx| {
                match result {
                    Ok(Some(release))
                        if update::newer(env!("CARGO_PKG_VERSION"), &release.tag_name) =>
                    {
                        app.update = Some(release);
                    }
                    Ok(_) if manual => {
                        app.info = Some(format!(
                            "mstodo {} is the latest version",
                            env!("CARGO_PKG_VERSION")
                        ));
                    }
                    Ok(_) => {}
                    Err(e) => {
                        log::warn!("update check: {e}");
                        if manual {
                            app.toast = Some(format!("Couldn't check for updates: {e}"));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
