//! List edits: add, rename, reorder, delete, icons.

use super::{Inputs, State};
use jiff::Timestamp;
use mstodo_api::patch;
use mstodo_core::outbox::{self, Op};
use mstodo_core::{View, order};

impl State {
    /// The "new list" field was submitted.
    pub fn add_list(&mut self) {
        let name = Inputs::typed(&self.inputs.new_list);
        if name.is_empty() {
            return;
        }
        let queue_list = |app: &mut State, name: String| {
            let local_id = outbox::new_id();
            app.queue(Op::CreateFolder {
                local_id: local_id.clone(),
                name,
            });
            app.view = View::Folder(local_id);
        };
        let started = if self.offline_mode() {
            queue_list(self, name);
            true
        } else {
            let text = name.clone();
            self.run(
                move |s| s.call(|c| c.create_folder(&text, Timestamp::now())),
                move |app, result| match result {
                    Ok(folder) => {
                        app.view = View::Folder(folder.id.clone());
                        app.store.set_folder_tasks(&folder.id, Vec::new());
                        app.store.upsert_folder(folder);
                    }
                    Err(e) if app.defer_write(&e) => queue_list(app, name),
                    Err(e) => app.fail("Creating the list", e),
                },
            )
        };
        if started {
            self.inputs.new_list.replace_text("");
        }
    }

    /// The list's name field in the header was submitted.
    pub fn rename_list(&mut self) {
        let name = Inputs::typed(&self.inputs.list_name);
        let View::Folder(id) = self.view.clone() else {
            return;
        };
        if name.is_empty() {
            return;
        }
        if self.offline_mode() {
            return self.queue(Op::RenameFolder { list: id, name });
        }
        let op = Op::RenameFolder {
            list: id.clone(),
            name: name.clone(),
        };
        self.run(
            move |s| s.call(|c| c.rename_folder(&id, &name)),
            move |app, result| match result {
                Ok(folder) => app.store.upsert_folder(folder),
                Err(e) if app.defer_write(&e) => app.queue(op),
                Err(e) => app.fail("Renaming the list", e),
            },
        );
    }

    /// Put a custom list at position `to` of the user's lists and save the new order.
    pub fn move_list_to(&mut self, id: &str, to: usize) {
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
        let ops: Vec<Op> = changes
            .iter()
            .map(|(list, at)| Op::MoveFolder {
                list: list.clone(),
                at: patch::millis(*at),
            })
            .collect();
        if self.offline_mode() {
            ops.into_iter().for_each(|op| self.queue(op));
            return;
        }
        self.run(
            move |s| {
                for (list, at) in &changes {
                    s.call(|c| c.move_folder(list, *at))?;
                }
                Ok(())
            },
            move |app, result| match result {
                Ok(()) => {}
                Err(e) if app.defer_write(&e) => ops.into_iter().for_each(|op| app.queue(op)),
                Err(e) => {
                    app.fail("Moving the list", e);
                    app.sync();
                }
            },
        );
    }

    pub fn delete_list(&mut self, id: String) {
        if self.offline_mode() {
            return self.queue(Op::DeleteFolder { list: id });
        }
        let call_id = id.clone();
        self.run(
            move |s| s.call(|c| c.delete_folder(&call_id)),
            move |app, result| match result {
                Ok(()) => {
                    app.store.remove_folder(&id);
                    app.fix_selection();
                }
                Err(e) if app.defer_write(&e) => app.queue(Op::DeleteFolder { list: id }),
                Err(e) => app.fail("Deleting the list", e),
            },
        );
    }

    /// Give a custom list an icon (`list` is the plain one).
    pub fn set_list_icon(&mut self, id: &str, name: &str) {
        if name == "list" {
            self.ui.list_icons.remove(id);
        } else {
            self.ui.list_icons.insert(id.into(), name.into());
        }
        self.save_ui();
    }
}
