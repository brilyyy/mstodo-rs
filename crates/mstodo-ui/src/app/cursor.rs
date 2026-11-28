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
        if let Some(at) = self.cursor.as_deref().and_then(|id| self.child_index(id)) {
            self.rows_scroll.scroll_to_item(at);
        }
        cx.notify();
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
                    .child(div().text_color(muted).child(*what))
            });
            dialog
                .title("Keyboard shortcuts")
                .width(px(520.))
                .max_w(dialog_max_width(window))
                .child(v_flex().gap_1().children(rows))
        });
    }
}
