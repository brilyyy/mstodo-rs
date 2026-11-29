//! Keyboard navigation over the visible rows, and the shortcuts dialog.

use super::*;

impl TodoApp {
    pub(super) fn sections<'a>(&'a self, today: Date) -> (Vec<&'a Task>, Vec<&'a Task>) {
        let shown = match &self.frozen {
            Some((view, shown, _)) if *view == self.view => shown.as_slice(),
            _ => &[],
        };
        let (open, done) = self.store.sections(&self.view, today, shown);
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
    pub(super) fn visible(&self) -> Vec<String> {
        let (open, done) = self.sections(today());
        let open = open.into_iter().filter(|_| self.open_expanded);
        let done = done.into_iter().filter(|_| self.done_expanded);
        open.chain(done).map(|t| t.id.clone()).collect()
    }

    /// Position of a task among the scroll area's children (section headers count).
    pub(super) fn child_index(&self, id: &str) -> Option<usize> {
        let (open, done) = self.sections(today());
        let mut at = 0;
        for (rows, expanded) in [(open, self.open_expanded), (done, self.done_expanded)] {
            if rows.is_empty() {
                continue;
            }
            at += 1;
            if expanded {
                if let Some(i) = rows.iter().position(|t| t.id == id) {
                    return Some(at + i);
                }
                at += rows.len();
            }
        }
        None
    }

    pub(super) fn move_cursor(&mut self, forward: bool, cx: &mut Context<Self>) {
        let rows = self.visible();
        self.cursor = nav::step(&rows, self.cursor.as_deref(), forward).cloned();
        self.move_cursor_into_view();
        cx.notify();
    }

    /// j/k: the next task, or the next list while the keyboard is on the lists.
    pub(super) fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.lists_focus {
            let view = self
                .store
                .view_offset(&self.view, if forward { 1 } else { -1 });
            self.go_to(view, window, cx);
        } else {
            self.move_cursor(forward, cx);
        }
    }

    /// gg / G: the first or last task on screen.
    pub(super) fn jump(&mut self, last: bool, cx: &mut Context<Self>) {
        let rows = self.visible();
        let pick = if last { rows.last() } else { rows.first() };
        if let Some(id) = pick.cloned() {
            self.cursor = Some(id);
            self.move_cursor_into_view();
        }
        cx.notify();
    }

    fn move_cursor_into_view(&self) {
        if let Some(at) = self.cursor.as_deref().and_then(|id| self.child_index(id)) {
            self.rows_scroll.scroll_to_item(at);
        }
    }

    /// h: close the details, else move to the lists (the drawer in a narrow window).
    pub(super) fn pane_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_some() {
            self.close_detail(cx);
        } else {
            self.lists_focus = true;
            self.drawer_open = look::layout(window.viewport_size().width) == Layout::Narrow;
        }
        cx.notify();
    }

    /// l: back from the lists to the tasks, else open the details of the task under the cursor.
    pub(super) fn pane_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.lists_focus {
            self.lists_focus = false;
            self.drawer_open = false;
            if self.cursor.is_none() {
                self.move_cursor(true, cx);
            }
        } else if let Some(id) = self.cursor.clone()
            && self.selected.as_deref() != Some(id.as_str())
        {
            self.select_task(&id, window, cx);
        }
        cx.notify();
    }

    /// e: open the details of the task under the cursor and put the caret in its name.
    pub(super) fn rename_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.cursor.clone().or_else(|| self.selected.clone()) else {
            return;
        };
        if self.selected.as_deref() != Some(id.as_str()) {
            self.select_task(&id, window, cx);
        }
        self.title.update(cx, |i, cx| i.focus(window, cx));
    }

    pub(super) fn cursor_task(&self) -> Option<&Task> {
        self.cursor.as_deref().and_then(|id| self.store.task(id))
    }

    pub(super) fn go_to(
        &mut self,
        view: Option<View>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = view.filter(|v| *v != self.view) {
            self.select_view(view, window, cx);
        }
    }

    pub(super) fn show_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.help.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let muted = cx.theme().muted_foreground;
            let rows = rows.iter().map(|(keys, what)| {
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .w(px(130.))
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(*keys),
                    )
                    .child(div().flex_1().min_w_0().text_color(muted).child(*what))
            });
            dialog
                .title("Keyboard shortcuts")
                .width(px(520.))
                .max_w(dialog_max_width(window))
                .child(v_flex().gap_1().children(rows))
        });
    }
}
