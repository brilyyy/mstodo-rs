//! List edits and the confirm dialog.

use super::*;

impl TodoApp {
    pub(super) fn add_list(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let queue_list = |app: &mut Self, name: String, cx: &mut Context<Self>| {
            let local_id = outbox::new_id();
            app.queue(
                Op::CreateFolder {
                    local_id: local_id.clone(),
                    name,
                },
                cx,
            );
            app.view = View::Folder(local_id);
        };
        let started = if self.offline_mode() {
            queue_list(self, name, cx);
            true
        } else {
            let text = name.clone();
            self.run(
                cx,
                move |s| s.call(|c| c.create_folder(&text, Timestamp::now())),
                move |app, result, cx| match result {
                    Ok(folder) => {
                        app.view = View::Folder(folder.id.clone());
                        app.store.set_folder_tasks(&folder.id, Vec::new());
                        app.store.upsert_folder(folder);
                    }
                    Err(e) if e.is_offline() => queue_list(app, name, cx),
                    Err(e) => app.fail("Creating the list", e),
                },
            )
        };
        if started {
            self.new_list
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    pub(super) fn rename_list(&mut self, name: String, _: &mut Window, cx: &mut Context<Self>) {
        let View::Folder(id) = self.view.clone() else {
            return;
        };
        if self.offline_mode() {
            return self.queue(Op::RenameFolder { list: id, name }, cx);
        }
        let op = Op::RenameFolder {
            list: id.clone(),
            name: name.clone(),
        };
        self.run(
            cx,
            move |s| s.call(|c| c.rename_folder(&id, &name)),
            move |app, result, cx| match result {
                Ok(folder) => app.store.upsert_folder(folder),
                Err(e) if e.is_offline() => app.queue(op, cx),
                Err(e) => app.fail("Renaming the list", e),
            },
        );
    }

    /// Put a custom list at position `to` of the user's lists and save the new order.
    pub(super) fn move_list_to(&mut self, id: &str, to: usize, cx: &mut Context<Self>) {
        let custom: Vec<(String, Timestamp)> = self
            .store
            .custom_folders()
            .iter()
            .map(|f| {
                let at = f.order_date_time.as_deref().and_then(|t| t.parse().ok());
                (f.id.clone(), at.unwrap_or(Timestamp::UNIX_EPOCH))
            })
            .collect();
        let changes = order::reorder(&custom, id, to);
        if changes.is_empty() {
            return;
        }
        for (list, at) in &changes {
            self.store.set_folder_order(list, patch::millis(*at));
        }
        cx.notify();
        let ops: Vec<Op> = changes
            .iter()
            .map(|(list, at)| Op::MoveFolder {
                list: list.clone(),
                at: patch::millis(*at),
            })
            .collect();
        if self.offline_mode() {
            ops.into_iter().for_each(|op| self.queue(op, cx));
            return;
        }
        self.run(
            cx,
            move |s| {
                for (list, at) in &changes {
                    s.call(|c| c.move_folder(list, *at))?;
                }
                Ok(())
            },
            move |app, result, cx| match result {
                Ok(()) => {}
                Err(e) if e.is_offline() => ops.into_iter().for_each(|op| app.queue(op, cx)),
                Err(e) => {
                    app.fail("Moving the list", e);
                    app.sync(cx);
                }
            },
        );
    }

    pub(super) fn delete_list(&mut self, id: String, cx: &mut Context<Self>) {
        if self.offline_mode() {
            return self.queue(Op::DeleteFolder { list: id }, cx);
        }
        let call_id = id.clone();
        self.run(
            cx,
            move |s| s.call(|c| c.delete_folder(&call_id)),
            move |app, result, cx| match result {
                Ok(()) => {
                    app.store.remove_folder(&id);
                    app.fix_selection();
                }
                Err(e) if e.is_offline() => app.queue(Op::DeleteFolder { list: id }, cx),
                Err(e) => app.fail("Deleting the list", e),
            },
        );
    }

    pub(super) fn confirm(
        &self,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_ok: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let this = cx.entity();
        let on_ok = std::rc::Rc::new(on_ok);
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (this, on_ok) = (this.clone(), on_ok.clone());
            dialog
                .title(title)
                .description("This can't be undone.")
                .confirm()
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    this.update(cx, |app, cx| on_ok(app, cx));
                    true
                })
        });
    }
}
