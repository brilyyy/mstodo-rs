//! The command palette (Ctrl+K, `:`): jump to a list or run an action on the task under the cursor.
//! Also the update check, which the palette and startup run.

use super::*;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use std::rc::Rc;

type Run = Rc<dyn Fn(&mut TodoApp, &mut Window, &mut Context<TodoApp>)>;

/// One group of the palette: heading, then (label, what it does).
type Group = (&'static str, Vec<(String, Run)>);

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

    fn palette_groups(&self) -> Vec<Group> {
        let lists = self
            .store
            .nav_views()
            .into_iter()
            .enumerate()
            .map(|(n, view)| (format!("go {}", self.title_of(&view)), act(keys::GoView(n))))
            .collect();
        let mut groups = vec![("Lists", lists)];

        if let Some(task) = self
            .cursor_task()
            .or_else(|| self.selected.as_deref().and_then(|id| self.store.task(id)))
        {
            let id = task.id.as_str();
            let now = now_local();
            let tz = now.time_zone().clone();
            let today = now.date();
            let due_or_today = time::due_date(task).unwrap_or(today);
            let mut items: Vec<(String, Run)> = vec![
                (
                    if task.is_completed() {
                        "reopen"
                    } else {
                        "done"
                    }
                    .into(),
                    act(keys::ToggleDone),
                ),
                ("star / unstar".into(), act(keys::ToggleImportant)),
                ("my day on / off".into(), act(keys::ToggleMyDay)),
                ("rename".into(), act(keys::Rename)),
                ("delete".into(), act(keys::DeleteTask)),
            ];
            let days = [
                ("today", Some(today)),
                ("tomorrow", today.tomorrow().ok()),
                ("next monday", today.nth_weekday(1, Weekday::Monday).ok()),
            ];
            for (label, day) in days {
                if let Some(day) = day {
                    let set = Self::edit_run(id, patch::due(day, &tz));
                    items.push((format!("due {label}"), set));
                }
            }
            if time::due_date(task).is_some() {
                items.push(("due clear".into(), Self::edit_run(id, patch::clear_due())));
            }
            for (label, at) in reminder_presets() {
                let label = format!("remind {}", label.to_lowercase());
                items.push((label, Self::edit_run(id, patch::reminder(at))));
            }
            if time::reminder_at(task).is_some() {
                let off = Self::edit_run(id, patch::reminder_off());
                items.push(("remind off".into(), off));
            }
            for kind in ["Daily", "Weekdays", "Weekly", "Monthly", "Yearly"] {
                let set = Self::edit_run(id, patch::recurrence(kind, due_or_today, &tz));
                items.push((format!("repeat {}", kind.to_lowercase()), set));
            }
            if task.recurrence_type().is_some() {
                let off = Self::edit_run(id, patch::clear_recurrence());
                items.push(("repeat never".into(), off));
            }
            groups.push(("Task", items));
        }

        let app = vec![
            ("new task".into(), act(keys::NewTask)),
            ("new list".into(), act(keys::NewList)),
            ("sync now".into(), act(keys::SyncNow)),
            ("settings".into(), act(keys::ShowSettings)),
            ("keyboard shortcuts".into(), act(keys::ShowHelp)),
            (
                "check for updates".into(),
                Rc::new(
                    |app: &mut TodoApp, _: &mut Window, cx: &mut Context<TodoApp>| {
                        app.check_update(true, cx)
                    },
                ) as Run,
            ),
            ("quit".into(), act(keys::Quit)),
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
        let groups = Rc::new(self.palette_groups());
        let state = cx.new(|cx| CommandState::new(window, cx));
        state.update(cx, |s, cx| s.set_query(query, window, cx));
        let this = cx.entity();
        let focus = state.clone();
        window.open_dialog(cx, move |dialog, window, _| {
            let (groups, this) = (groups.clone(), this.clone());
            let command = groups.iter().fold(
                Command::new(&state).placeholder("Go to a list or run a command…"),
                |command, (heading, items)| {
                    let items = items
                        .iter()
                        .map(|(label, _)| CommandItem::new().label(label.clone()));
                    command.group(CommandGroup::new().label(*heading).items(items))
                },
            );
            dialog
                .width(px(520.))
                .max_w(dialog_max_width(window))
                .child(command.on_confirm(move |at, window, cx| {
                    let Some((_, run)) = groups
                        .get(at.section)
                        .and_then(|(_, items)| items.get(at.row))
                    else {
                        return;
                    };
                    let run = run.clone();
                    window.close_dialog(cx);
                    this.update(cx, |app, cx| {
                        app.focus.focus(window, cx);
                        run(app, window, cx);
                    });
                }))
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
