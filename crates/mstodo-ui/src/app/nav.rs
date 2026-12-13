//! Selection and the keyboard cursor over the visible rows.

use super::clock::today;
use super::{Dialog, Effect, State};
use crate::ui::layout::{Layout, layout_for};
use mstodo_api::Task;
use mstodo_core::{View, highlight, nav};

/// Rows are about this tall; a half page moves by that many.
const ROW_HEIGHT: f32 = 44.;

impl State {
    pub fn sections<'a>(&'a self) -> (Vec<&'a Task>, Vec<&'a Task>) {
        let shown = match &self.frozen {
            Some((view, shown, _)) if *view == self.view => shown.as_slice(),
            _ => &[],
        };
        let (open, done) = self.store.sections(&self.view, today(), shown);
        let Some(key) = &self.prefix_filter else {
            return (open, done);
        };
        let keep = |rows: Vec<&'a Task>| -> Vec<&'a Task> {
            rows.into_iter()
                .filter(|t| {
                    highlight::prefix(&t.subject).is_some_and(|p| p.eq_ignore_ascii_case(key))
                })
                .collect()
        };
        (keep(open), keep(done))
    }

    /// Task ids on screen in order; rows of a collapsed section are not on screen.
    pub fn visible(&self) -> Vec<String> {
        let (open, done) = self.sections();
        let open = open.into_iter().filter(|_| self.open_expanded);
        let done = done.into_iter().filter(|_| self.done_expanded);
        open.chain(done).map(|t| t.id.clone()).collect()
    }

    pub fn layout(&self) -> Layout {
        layout_for(self.viewport.0)
    }

    fn reveal_cursor(&mut self) {
        if let Some(id) = self.cursor.clone() {
            if self.selected.is_some() && self.selected.as_ref() != Some(&id) {
                self.select_task(&id);
                self.push(Effect::ScrollTo("title".into()));
            }
            self.push(Effect::ScrollTo(format!("task-{id}")));
        }
    }

    pub(super) fn move_cursor(&mut self, forward: bool) {
        let rows = self.visible();
        self.cursor = nav::step(&rows, self.cursor.as_deref(), forward).cloned();
        self.reveal_cursor();
    }

    /// j/k: the next task, or the next list while the keyboard is on the lists.
    pub(super) fn step(&mut self, forward: bool) {
        if self.lists_focus {
            let view = self
                .store
                .view_offset(&self.view, if forward { 1 } else { -1 });
            self.go_to(view);
        } else {
            self.move_cursor(forward);
        }
    }

    /// gg / G: the first or last task on screen.
    pub(super) fn jump(&mut self, last: bool) {
        let rows = self.visible();
        let pick = if last { rows.last() } else { rows.first() };
        if let Some(id) = pick.cloned() {
            self.cursor = Some(id);
            self.reveal_cursor();
        }
    }

    /// Ctrl+D / Ctrl+U: the cursor moves by about half a window of rows, stopping at the ends.
    pub(super) fn half_page(&mut self, down: bool) {
        let rows = self.visible();
        if rows.is_empty() {
            return;
        }
        let step = ((self.viewport.1 / 2. / ROW_HEIGHT) as usize).max(1);
        let at = self
            .cursor
            .as_deref()
            .and_then(|id| rows.iter().position(|r| r == id));
        let to = match (at, down) {
            (None, true) => step.min(rows.len()) - 1,
            (None, false) => 0,
            (Some(i), true) => (i + step).min(rows.len() - 1),
            (Some(i), false) => i.saturating_sub(step),
        };
        self.cursor = Some(rows[to].clone());
        self.reveal_cursor();
    }

    /// h: close the details, else move to the lists (the drawer in a narrow window).
    pub(super) fn pane_left(&mut self) {
        if self.selected.is_some() {
            self.close_detail();
        } else {
            self.lists_focus = true;
            self.drawer_open = self.layout() == Layout::Narrow;
        }
    }

    /// l: back from the lists to the tasks, else open the details of the task under the cursor.
    pub(super) fn pane_right(&mut self) {
        if self.lists_focus {
            self.lists_focus = false;
            self.drawer_open = false;
            if self.cursor.is_none() {
                self.move_cursor(true);
            }
        } else if let Some(id) = self.cursor.clone()
            && self.selected.as_deref() != Some(id.as_str())
        {
            self.select_task(&id);
        }
    }

    /// e: open the details of the task under the cursor and put the caret in its name.
    pub(super) fn rename_cursor(&mut self) {
        let Some(id) = self.cursor.clone().or_else(|| self.selected.clone()) else {
            return;
        };
        if self.selected.as_deref() != Some(id.as_str()) {
            self.select_task(&id);
        }
        self.push(Effect::Focus("title"));
    }

    pub fn cursor_task(&self) -> Option<&Task> {
        self.cursor.as_deref().and_then(|id| self.store.task(id))
    }

    pub(super) fn go_to(&mut self, view: Option<View>) {
        if let Some(view) = view.filter(|v| *v != self.view) {
            self.select_view(view);
        }
    }

    /// Escape: leave the input first, then close the dialog, the drawer, the details, the filter, the ring.
    pub fn escape(&mut self) {
        if !matches!(self.dialog, Dialog::None) {
            self.dialog = Dialog::None;
        } else if self.lists_focus || (self.layout() == Layout::Narrow && self.drawer_open) {
            self.lists_focus = false;
            self.drawer_open = false;
        } else if self.selected.is_some() {
            self.close_detail();
        } else if self.prefix_filter.is_some() {
            self.prefix_filter = None;
        } else {
            self.cursor = None;
        }
    }
}
