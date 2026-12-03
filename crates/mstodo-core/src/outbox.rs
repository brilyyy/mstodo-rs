//! Changes made while offline (or while the connection dropped), kept on disk and sent in order
//! once the server answers again. Local wins: each change is replayed as it was made.
//!
//! Things created offline get a `local-…` id; once the server has made the real one, `remap`
//! swaps it in everything that still refers to it. The UI runs one op at a time (`start`, send,
//! `finish`), so the queue never needs a lock.

use crate::session::Session;
use crate::snapshot::write_private;
use crate::store::Store;
use jiff::Timestamp;
use mstodo_api::{Result, patch};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::paths::{self, Dir};

const LOCAL: &str = "local-";

pub fn new_id() -> String {
    format!("{LOCAL}{}", uuid::Uuid::new_v4())
}

pub fn is_local(id: &str) -> bool {
    id.starts_with(LOCAL)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum Op {
    CreateTask {
        local_id: String,
        folder: String,
        subject: String,
    },
    /// A body from `mstodo_api::patch`.
    Patch {
        folder: String,
        task: String,
        body: Value,
    },
    DeleteTask {
        task: String,
    },
    AddStep {
        task: String,
        local_id: String,
        subject: String,
    },
    SetStep {
        task: String,
        step: String,
        done: bool,
    },
    CreateFolder {
        local_id: String,
        name: String,
    },
    RenameFolder {
        list: String,
        name: String,
    },
    /// `at` is `patch::millis`, which `Timestamp` parses back.
    MoveFolder {
        list: String,
        at: String,
    },
    DeleteFolder {
        list: String,
    },
}

impl Op {
    /// Every id this op names.
    fn ids(&self) -> Vec<&str> {
        match self {
            Op::CreateTask {
                local_id, folder, ..
            } => vec![local_id, folder],
            Op::Patch { folder, task, .. } => vec![folder, task],
            Op::DeleteTask { task } => vec![task],
            Op::AddStep { task, local_id, .. } => vec![task, local_id],
            Op::SetStep { task, step, .. } => vec![task, step],
            Op::CreateFolder { local_id, .. } => vec![local_id],
            Op::RenameFolder { list, .. }
            | Op::MoveFolder { list, .. }
            | Op::DeleteFolder { list } => vec![list],
        }
    }

    fn ids_mut(&mut self) -> Vec<&mut String> {
        match self {
            Op::CreateTask {
                local_id, folder, ..
            } => vec![local_id, folder],
            Op::Patch { folder, task, .. } => vec![folder, task],
            Op::DeleteTask { task } => vec![task],
            Op::AddStep { task, local_id, .. } => vec![task, local_id],
            Op::SetStep { task, step, .. } => vec![task, step],
            Op::CreateFolder { local_id, .. } => vec![local_id],
            Op::RenameFolder { list, .. }
            | Op::MoveFolder { list, .. }
            | Op::DeleteFolder { list } => vec![list],
        }
    }

    /// The local id this op asks the server to make real.
    pub fn creates(&self) -> Option<&str> {
        match self {
            Op::CreateTask { local_id, .. }
            | Op::AddStep { local_id, .. }
            | Op::CreateFolder { local_id, .. } => Some(local_id),
            _ => None,
        }
    }

    /// The local effect of the op. Safe to repeat: the store may already hold it.
    pub fn apply(&self, store: &mut Store) {
        match self {
            Op::CreateTask {
                local_id,
                folder,
                subject,
            } => {
                if store.task(local_id).is_none()
                    && let Ok(task) = serde_json::from_value(json!({
                        "Id": local_id, "ParentFolderId": folder, "Subject": subject,
                        "Status": "NotStarted", "Importance": "Normal",
                    }))
                {
                    store.upsert_task(task);
                }
            }
            Op::Patch { task, body, .. } => {
                store.apply_patch(task, body);
            }
            Op::DeleteTask { task } => {
                store.remove_task(task);
            }
            Op::AddStep {
                task,
                local_id,
                subject,
            } => {
                if let Some(mut t) = store.task(task).cloned()
                    && !t.subtasks.iter().any(|s| &s.id == local_id)
                    && let Ok(step) =
                        serde_json::from_value(json!({ "Id": local_id, "Subject": subject }))
                {
                    t.subtasks.push(step);
                    store.upsert_task(t);
                }
            }
            Op::SetStep { task, step, done } => {
                if let Some(mut t) = store.task(task).cloned() {
                    t.subtasks
                        .iter_mut()
                        .filter(|s| &s.id == step)
                        .for_each(|s| s.is_completed = *done);
                    store.upsert_task(t);
                }
            }
            Op::CreateFolder { local_id, name } => {
                if store.folder(local_id).is_none()
                    && let Ok(folder) = serde_json::from_value(json!({
                        "Id": local_id, "Name": name,
                        "OrderDateTime": patch::millis(Timestamp::now()),
                    }))
                {
                    store.upsert_folder(folder);
                    store.set_folder_tasks(local_id, Vec::new());
                }
            }
            Op::RenameFolder { list, name } => {
                if let Some(mut f) = store.folder(list).cloned() {
                    f.name = name.clone();
                    store.upsert_folder(f);
                }
            }
            Op::MoveFolder { list, at } => store.set_folder_order(list, at.clone()),
            Op::DeleteFolder { list } => store.remove_folder(list),
        }
    }

    /// Send it. For a create: the local id and the one the server made.
    pub fn send(&self, s: &Session) -> Result<Option<(String, String)>> {
        let now = Timestamp::now();
        Ok(match self {
            Op::CreateTask {
                local_id,
                folder,
                subject,
            } => {
                let task = s.call(|c| c.create_task(folder, subject, now))?;
                Some((local_id.clone(), task.id))
            }
            Op::Patch { folder, task, body } => {
                s.call(|c| c.update_task(folder, task, body))?;
                None
            }
            Op::DeleteTask { task } => {
                s.call(|c| c.delete_task(task))?;
                None
            }
            Op::AddStep {
                task,
                local_id,
                subject,
            } => {
                let step = s.call(|c| c.add_step(task, subject, now))?;
                Some((local_id.clone(), step.id))
            }
            Op::SetStep { task, step, done } => {
                s.call(|c| c.set_step_completed(task, step, *done))?;
                None
            }
            Op::CreateFolder { local_id, name } => {
                let folder = s.call(|c| c.create_folder(name, now))?;
                Some((local_id.clone(), folder.id))
            }
            Op::RenameFolder { list, name } => {
                s.call(|c| c.rename_folder(list, name))?;
                None
            }
            Op::MoveFolder { list, at } => {
                let at = at.parse().unwrap_or(now);
                s.call(|c| c.move_folder(list, at))?;
                None
            }
            Op::DeleteFolder { list } => {
                s.call(|c| c.delete_folder(list))?;
                None
            }
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Outbox {
    ops: VecDeque<Op>,
    /// The front op is on its way: it must stay put and unchanged until `finish`.
    #[serde(skip)]
    sending: bool,
}

/// `$XDG_STATE_HOME/mstodo-rs/outbox.json`: user data, so not in the cache directory.
pub fn default_path() -> Option<PathBuf> {
    Some(
        paths::base(Dir::State)?
            .join("mstodo-rs")
            .join("outbox.json"),
    )
}

impl Outbox {
    /// A missing or unreadable file gives an empty queue.
    pub fn load(path: &Path) -> Outbox {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| {
                serde_json::from_str(&text)
                    .inspect_err(|e| log::warn!("outbox unreadable, ignored: {e}"))
                    .ok()
            })
            .unwrap_or_default()
    }

    /// Written at once and fsynced: this is the only copy of the user's changes.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_private(path, &serde_json::to_vec(self)?)
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    pub fn len(&self) -> usize {
        self.ops.len()
    }

    /// Some waiting change names this id (a task or list).
    pub fn touches(&self, id: &str) -> bool {
        self.ops.iter().any(|op| op.ids().contains(&id))
    }

    /// Queue a change. Deleting something removes what was queued for it; deleting something
    /// that only exists locally sends nothing at all.
    pub fn push(&mut self, op: Op) {
        if let Op::DeleteTask { task: id } | Op::DeleteFolder { list: id } = &op {
            let in_flight_create =
                self.sending && self.ops.front().and_then(Op::creates) == Some(id);
            self.forget(id);
            if is_local(id) && !in_flight_create {
                return;
            }
        }
        // The front op may be on its way: only later ones can take more edits.
        let open = !self.sending || self.ops.len() > 1;
        if open
            && let Op::Patch { task, body, .. } = &op
            && let Some(Op::Patch {
                task: last,
                body: last_body,
                ..
            }) = self.ops.back_mut()
            && last == task
        {
            *last_body = patch::merge([std::mem::take(last_body), body.clone()]);
            return;
        }
        self.ops.push_back(op);
    }

    /// Remove every op about `id`, and about what those ops created.
    pub fn forget(&mut self, id: &str) {
        let mut gone = vec![id.to_string()];
        loop {
            let before = gone.len();
            for op in &self.ops {
                if let Some(made) = op.creates()
                    && op.ids().iter().any(|i| gone.iter().any(|g| g == i))
                    && !gone.iter().any(|g| g == made)
                {
                    gone.push(made.to_string());
                }
            }
            if gone.len() == before {
                break;
            }
        }
        let keep_front = self.sending;
        let mut index = 0;
        self.ops.retain(|op| {
            index += 1;
            (keep_front && index == 1) || !op.ids().iter().any(|i| gone.iter().any(|g| g == i))
        });
    }

    /// The op to send next, or none when empty or one is already on its way.
    pub fn start(&mut self) -> Option<Op> {
        if self.sending {
            return None;
        }
        let op = self.ops.front().cloned()?;
        self.sending = true;
        Some(op)
    }

    /// The op from `start` came back: `done` removes it, otherwise it stays for the next try.
    pub fn finish(&mut self, done: bool) {
        self.sending = false;
        if done {
            self.ops.pop_front();
        }
    }

    /// The server made `new` for `old`: use it everywhere that is still waiting.
    pub fn remap(&mut self, old: &str, new: &str) {
        for id in self.ops.iter_mut().flat_map(Op::ids_mut) {
            if id == old {
                *id = new.to_string();
            }
        }
    }

    /// Apply every waiting change again, on a store freshly loaded from the server.
    pub fn reapply(&self, store: &mut Store) {
        self.ops.iter().for_each(|op| op.apply(store));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(id: &str, folder: &str) -> Op {
        Op::CreateTask {
            local_id: id.into(),
            folder: folder.into(),
            subject: "x".into(),
        }
    }

    fn edit(task: &str, body: Value) -> Op {
        Op::Patch {
            folder: "f".into(),
            task: task.into(),
            body,
        }
    }

    #[test]
    fn edits_merge_but_never_into_the_op_on_its_way() {
        let mut o = Outbox::default();
        o.push(edit("t", patch::important(true)));
        o.push(edit("t", patch::subject("a")));
        assert_eq!(o.len(), 1);
        assert_eq!(
            o.start().unwrap(),
            edit("t", json!({"Importance": "High", "Subject": "a"}))
        );
        o.push(edit("t", patch::subject("b")));
        assert_eq!(o.len(), 2, "the first one is out; the news waits behind it");
        o.finish(true);
        assert_eq!(o.len(), 1);
    }

    #[test]
    fn deleting_what_was_never_sent_sends_nothing() {
        let mut o = Outbox::default();
        o.push(Op::CreateFolder {
            local_id: "local-F".into(),
            name: "n".into(),
        });
        o.push(create("local-T", "local-F"));
        o.push(edit("local-T", patch::important(true)));
        o.push(Op::AddStep {
            task: "local-T".into(),
            local_id: "local-S".into(),
            subject: "s".into(),
        });
        o.push(Op::SetStep {
            task: "local-T".into(),
            step: "local-S".into(),
            done: true,
        });
        o.push(edit("server-task", patch::important(true)));
        o.push(Op::DeleteFolder {
            list: "local-F".into(),
        });
        assert_eq!(o.len(), 1);
        assert!(o.touches("server-task"));
    }

    #[test]
    fn deleting_a_server_task_drops_its_edits_and_still_deletes() {
        let mut o = Outbox::default();
        o.push(edit("t", patch::important(true)));
        o.push(Op::DeleteTask { task: "t".into() });
        assert_eq!(o.ops, VecDeque::from([Op::DeleteTask { task: "t".into() }]));
    }

    #[test]
    fn remap_reaches_what_waits() {
        let mut o = Outbox::default();
        o.push(create("local-T", "f"));
        o.push(Op::AddStep {
            task: "local-T".into(),
            local_id: "local-S".into(),
            subject: "s".into(),
        });
        o.remap("local-T", "real");
        assert!(o.touches("real") && !o.touches("local-T"));
    }

    #[test]
    fn apply_is_repeatable() {
        let mut store = Store::default();
        let ops = [
            Op::CreateFolder {
                local_id: "local-F".into(),
                name: "n".into(),
            },
            create("local-T", "local-F"),
            Op::AddStep {
                task: "local-T".into(),
                local_id: "local-S".into(),
                subject: "s".into(),
            },
            edit("local-T", patch::important(true)),
            Op::SetStep {
                task: "local-T".into(),
                step: "local-S".into(),
                done: true,
            },
            Op::RenameFolder {
                list: "local-F".into(),
                name: "m".into(),
            },
        ];
        for _ in 0..2 {
            ops.iter().for_each(|op| op.apply(&mut store));
        }
        let t = store.task("local-T").unwrap();
        assert!(t.is_important());
        assert_eq!(t.subtasks.len(), 1);
        assert!(t.subtasks[0].is_completed);
        assert_eq!(store.tasks["local-F"].len(), 1);
        assert_eq!(store.folders.len(), 1);
        assert_eq!(store.folders[0].name, "m");
        Op::DeleteFolder {
            list: "local-F".into(),
        }
        .apply(&mut store);
        assert!(store.task("local-T").is_none());
    }

    #[test]
    fn survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("mstodo-outbox-{}", std::process::id()));
        let path = dir.join("outbox.json");
        let mut o = Outbox::default();
        o.push(create("local-T", "f"));
        o.save(&path).unwrap();
        assert_eq!(Outbox::load(&path).len(), 1);
        std::fs::write(&path, "not json").unwrap();
        assert!(Outbox::load(&path).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
