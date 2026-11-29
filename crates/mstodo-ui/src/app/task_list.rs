//! The task list: rows, sections, empty states, the main column.

use super::*;

impl TodoApp {
    pub(super) fn render_task(
        &self,
        task: &Task,
        number: usize,
        // A narrow window shows each row as a bordered card.
        card: bool,
        today: Date,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, hover, active) = (theme.muted_foreground, theme.list_hover, theme.list_active);
        let (overdue_color, today_color, number_color) = (
            titles::legible(theme, theme.danger, 0.),
            titles::legible(theme, theme.warning, 0.),
            titles::legible(theme, theme.primary, 0.),
        );
        // Each piece of the meta line, with its own color when it needs attention.
        let mut meta: Vec<(String, Option<Hsla>)> = Vec::new();
        if task.committed_day.as_deref().and_then(time::day_of) == Some(today)
            && self.view != View::MyDay
        {
            meta.push(("My Day".to_string(), None));
        }
        if !task.subtasks.is_empty() {
            let done = task.subtasks.iter().filter(|s| s.is_completed).count();
            meta.push((format!("{done} of {}", task.subtasks.len()), None));
        }
        if let Some(day) = time::due_date(task) {
            let overdue = day < today && !task.is_completed();
            let color = if overdue {
                Some(overdue_color)
            } else if day == today && !task.is_completed() {
                Some(today_color)
            } else {
                None
            };
            meta.push((
                format!(
                    "{}Due {}",
                    if overdue { "Overdue · " } else { "" },
                    time::day_label(day, today)
                ),
                color,
            ));
        }
        if task.recurrence_type().is_some() {
            meta.push(("Repeats".into(), None));
        }
        if task
            .body
            .as_ref()
            .is_some_and(|b| !note::body_text(b).is_empty())
        {
            meta.push(("Note".into(), None));
        }
        if self.view != View::Folder(task.parent_folder_id.clone())
            && let Some(folder) = self.store.folder(&task.parent_folder_id)
        {
            meta.push((folder.name.clone(), None));
        }
        let (id2, id3, id4, id5) = (
            task.id.clone(),
            task.id.clone(),
            task.id.clone(),
            task.id.clone(),
        );
        let important = task.is_important();
        let selected = self.selected.as_deref() == Some(&task.id);
        // Keyboard ring first, then the open task, then the card's own edge.
        let ring = if self.cursor.as_deref() == Some(&task.id) {
            cx.theme().ring
        } else if selected {
            number_color
        } else if card {
            cx.theme().border
        } else {
            transparent_black()
        };
        h_flex()
            .id(SharedString::from(format!("task-{}", task.id)))
            .w_full()
            .gap_3()
            .px_2()
            .map(|d| if card { d.py_2p5() } else { d.py_1p5() })
            .rounded_sm()
            .border_1()
            .border_color(ring)
            .when(selected, |d| d.bg(active))
            .hover(move |s| s.bg(hover))
            .child(
                div()
                    .w(px(22.))
                    .flex_none()
                    .text_xs()
                    .text_color(if selected { number_color } else { muted })
                    .child(format!("{number:02}")),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = Some(id5.clone());
                cx.notify();
            }))
            .child(
                Checkbox::new(SharedString::from(format!("done-{}", task.id)))
                    .checked(task.is_completed())
                    .accessibility_label(format!("Done: {}", task.subject))
                    .on_click(cx.listener(move |this, done: &bool, _, cx| {
                        this.set_completed(&id2, *done, cx)
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(titles::title(
                        &task.id,
                        &task.subject,
                        task.is_completed(),
                        theme,
                        {
                            let app = cx.entity();
                            move |key, _, cx| {
                                app.update(cx, |this, cx| {
                                    this.prefix_filter = Some(key);
                                    cx.notify();
                                })
                            }
                        },
                    ))
                    .when(!meta.is_empty(), |d| {
                        // Overdue and due today get their own color (4.5:1 on every row state), the rest stays quiet.
                        d.child(h_flex().flex_wrap().text_xs().text_color(muted).children(
                            meta.into_iter().enumerate().map(|(i, (text, color))| {
                                let text = if i == 0 { text } else { format!(" · {text}") };
                                div().when_some(color, |d, c| d.text_color(c)).child(text)
                            }),
                        ))
                    }),
            )
            .child(
                Button::new(SharedString::from(format!("star-{}", task.id)))
                    .icon(if important {
                        IconName::StarFill
                    } else {
                        IconName::Star
                    })
                    .ghost()
                    .small()
                    .tooltip(important_tip(important))
                    .accessibility_label(format!("{}: {}", important_tip(important), task.subject))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_task(&id3, patch::important(!important), cx)
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("detail-{}", task.id)))
                    .icon(IconName::ChevronRight)
                    .ghost()
                    .small()
                    .selected(selected)
                    .tooltip(if selected { "Close details" } else { "Details" })
                    .accessibility_label(format!("Details: {}", task.subject))
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.toggle_detail(&id4, window, cx)
                        }),
                    ),
            )
    }

    /// A collapsible section of the task list: header with count, then the rows when expanded.
    /// Flat, so the scroll area's children are headers and rows (`child_index`).
    pub(super) fn render_section(
        &self,
        label: &'static str,
        rows: Vec<impl IntoElement>,
        expanded: bool,
        toggle: fn(&mut Self) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (muted, hover) = (cx.theme().muted_foreground, cx.theme().list_hover);
        let header = h_flex()
            .id(label)
            .w_full()
            .px_2()
            .py_1()
            .gap_2()
            .rounded_sm()
            .text_xs()
            .text_color(muted)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(if expanded { "▾" } else { "▸" })
            .child(format!("{label} ({})", rows.len()))
            .on_click(cx.listener(move |this, _, _, cx| {
                let flag = toggle(this);
                *flag = !*flag;
                cx.notify();
            }));
        let rows = rows.into_iter().filter(|_| expanded);
        std::iter::once(header.into_any_element())
            .chain(rows.map(IntoElement::into_any_element))
            .collect()
    }

    /// What the list area says when it has no rows: still loading, failed, or really empty.
    pub(super) fn render_empty(&self, can_add: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let loaded = !self.store.folders.is_empty();
        let (title, detail, retry) = match &self.status {
            Status::Connecting | Status::Syncing if !loaded => {
                ("Loading your lists…".to_string(), String::new(), false)
            }
            Status::Error(e) if !loaded => ("Couldn't load your tasks".into(), e.clone(), true),
            _ => (
                match &self.prefix_filter {
                    Some(key) => format!("No “{key}:” tasks in {}", self.view_title()),
                    None => format!("No tasks in {}", self.view_title()),
                },
                if can_add {
                    "Type in “Add a task” above, or press Ctrl+N.".into()
                } else {
                    String::new()
                },
                false,
            ),
        };
        v_flex()
            .py_8()
            .px_4()
            .gap_2()
            .items_center()
            .text_center()
            .child(div().font_weight(FontWeight::MEDIUM).child(title))
            .when(!detail.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail),
                )
            })
            .when(retry, |d| {
                d.child(
                    Button::new("retry")
                        .icon(IconName::RefreshCw)
                        .label("Try again")
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| this.sync(cx))),
                )
            })
    }

    pub(super) fn render_main(
        &self,
        today: Date,
        layout: Layout,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let folder = match &self.view {
            View::Folder(id) => self.store.folder(id).cloned(),
            _ => None,
        };
        let editable_list = folder
            .as_ref()
            .is_some_and(|f| writable(f) && !f.is_default_folder);
        let can_add = folder.as_ref().is_none_or(writable);
        let (open, done) = self.sections(today);
        let narrow = layout == Layout::Narrow;
        let counts = format!("{} open · {} done", open.len(), done.len());
        let subtitle = match self.view {
            View::MyDay => format!("{} · {counts}", today.strftime("%A, %B %-d")),
            _ => counts,
        };
        let (accent, muted, field) = {
            let t = cx.theme();
            (
                titles::legible(t, t.primary, 0.),
                t.muted_foreground,
                t.border,
            )
        };
        let hash = move || {
            div()
                .text_color(accent)
                .font_weight(FontWeight::BOLD)
                .child("#")
        };
        let header = h_flex()
            .gap_2()
            .child(if editable_list {
                v_flex()
                    .flex_1()
                    .child(
                        div().font_weight(FontWeight::BOLD).child(
                            Input::new(&self.list_name)
                                .appearance(false)
                                .with_size(gpui_kit::component::Size::Size(px(28.)))
                                .prefix(hash()),
                        ),
                    )
                    .child(div().text_sm().text_color(muted).child(subtitle))
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child(hash())
                            .child(div().text_color(accent).child(self.view_title())),
                    )
                    .child(div().text_sm().text_color(muted).child(subtitle))
                    .into_any_element()
            })
            .when_some(folder.filter(|_| editable_list), |row, folder| {
                row.child(
                    Button::new("delete-list")
                        .icon(IconName::Delete)
                        .ghost()
                        .small()
                        .tooltip("Delete list")
                        .accessibility_label("Delete list")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let id = folder.id.clone();
                            this.confirm("Delete this list?", window, cx, move |app, cx| {
                                app.delete_list(id.clone(), cx)
                            });
                        })),
                )
            });
        let new_task = self.new_task.clone();
        let prompt = move |edge: Hsla| {
            div().rounded_sm().border_1().border_color(edge).child(
                Input::new(&new_task).appearance(false).prefix(
                    div()
                        .pl_1()
                        .text_color(accent)
                        .font_weight(FontWeight::BOLD)
                        .child(">"),
                ),
            )
        };
        let open: Vec<_> = open
            .into_iter()
            .enumerate()
            .map(|(i, t)| self.render_task(t, i + 1, narrow, today, cx))
            .collect();
        let done: Vec<_> = done
            .into_iter()
            .enumerate()
            .map(|(i, t)| self.render_task(t, i + 1, narrow, today, cx))
            .collect();
        let (open_expanded, done_expanded) = (self.open_expanded, self.done_expanded);
        let empty = open.is_empty() && done.is_empty();
        v_flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .map(|d| if narrow { d.p_3() } else { d.p_4() })
            .gap_3()
            .child(header)
            .when_some(self.prefix_filter.clone(), |d, key| {
                d.child(
                    h_flex().child(
                        Button::new("clear-filter")
                            .icon(IconName::Close)
                            .label(format!("{key}:"))
                            .small()
                            .tooltip("Show all tasks (Esc)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefix_filter = None;
                                cx.notify();
                            })),
                    ),
                )
            })
            .when(can_add && !narrow, |d| d.child(prompt(field)))
            .child(
                v_flex()
                    .id("rows")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .gap_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.rows_scroll)
                    .when(!open.is_empty(), |d| {
                        d.children(self.render_section(
                            "tasks",
                            open,
                            open_expanded,
                            |app| &mut app.open_expanded,
                            cx,
                        ))
                    })
                    .when(!done.is_empty(), |d| {
                        d.children(self.render_section(
                            "completed",
                            done,
                            done_expanded,
                            |app| &mut app.done_expanded,
                            cx,
                        ))
                    })
                    .when(empty, |d| d.child(self.render_empty(can_add, cx)))
                    .vertical_scrollbar(&self.rows_scroll),
            )
            // Within thumb reach on a narrow window, with the accent edge.
            .when(can_add && narrow, |d| d.child(prompt(accent)))
    }
}
