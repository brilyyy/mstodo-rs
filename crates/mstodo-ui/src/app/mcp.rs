//! Requests from `mstodo-mcp` (AI agents): answered from the store; edits take the same path as
//! clicks, so they show at once, save in the background and wait in the outbox when offline.

use super::*;
use mstodo_mcp::{Action, Outcome};

impl TodoApp {
    pub(super) fn on_mcp(
        &mut self,
        line: String,
        reply: mpsc::Sender<Option<String>>,
        cx: &mut Context<Self>,
    ) {
        let answer = match mstodo_mcp::handle(&self.store, &now_local(), &line) {
            Outcome::Reply(text) => Some(text),
            Outcome::None => None,
            Outcome::Write {
                id,
                action: Action::Edit { task, patch },
            } => {
                self.edit_task(&task, patch, cx);
                Some(self.mcp_task(id, &task))
            }
            Outcome::Write {
                id,
                action:
                    Action::Add {
                        folder,
                        subject,
                        extra,
                    },
            } => {
                let done: edits::Created = Box::new(move |app, made| {
                    let text = match made {
                        Ok(task) => app.mcp_task(id, &task),
                        Err(msg) => mstodo_mcp::reply_err(id, &msg),
                    };
                    reply.send(Some(text)).ok();
                });
                // Not connected never gets here: offline the task goes to the outbox at once.
                self.create_task(folder, subject, extra, Some(done), cx);
                return;
            }
        };
        reply.send(answer).ok();
    }

    /// The task as it is now (edits included), as a tool answer.
    fn mcp_task(&self, id: Value, task: &str) -> String {
        match self.store.task(task) {
            Some(t) => mstodo_mcp::reply_ok(id, mstodo_mcp::task_json(&self.store, t, today())),
            None => mstodo_mcp::reply_err(id, "the task is gone"),
        }
    }
}
