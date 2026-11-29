//! The detail pane of the selected task.

use super::*;

impl TodoApp {
    /// `full`: the details take the main column (with a back button) instead of a side pane.
    pub(super) fn render_detail(
        &self,
        task: &Task,
        today: Date,
        full: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let this = cx.entity();
        let id = task.id.clone();
        let t = cx.theme();
        let legible = |c| titles::legible(t, c, 0.);
        let (muted, border, field_bg, hover) =
            (t.muted_foreground, t.border, t.background, t.list_hover);
        let (accent, ok, warn, info, danger) = (
            legible(t.primary),
            legible(t.success),
            legible(t.warning),
            legible(t.info),
            legible(t.danger),
        );
        // `key:` then its value, like a front matter block.
        let field = |key: &'static str, value: AnyElement| {
            h_flex()
                .gap_2()
                .min_h(px(24.))
                .child(div().w(px(96.)).flex_none().text_color(muted).child(key))
                .child(h_flex().flex_1().min_w_0().child(value))
        };
        // A value that does something when clicked: plain coloured text until hovered.
        let value = |name: &'static str, text: String, color: Hsla| {
            Button::new(name)
                .label(text)
                .ghost()
                .small()
                .text_color(color)
        };
        let heading = |text: &'static str| {
            div()
                .pt_1()
                .font_weight(FontWeight::BOLD)
                .text_color(muted)
                .child(text)
        };

        let done = task.is_completed();
        let important = task.is_important();
        let in_my_day = task.committed_day.as_deref().and_then(time::day_of) == Some(today);
        let reminder = time::reminder_at(task).map(|at| {
            let local = at.to_zoned_datetime(now_local().time_zone().clone());
            format!(
                "{} · {}",
                local.strftime("%H:%M"),
                time::day_label(local.date(), today).to_lowercase()
            )
        });
        let repeat = task.recurrence_type().map(|k| k.to_lowercase());
        let list = self
            .store
            .folder(&task.parent_folder_id)
            .map(|f| look::slug(&f.name));
        let tag = highlight::prefix(&task.subject).map(|p| format!("[{}]", p.to_lowercase()));

        let menu_item = |this: &Entity<Self>, id: &str, label: String, body: Value| {
            let (this, id) = (this.clone(), id.to_string());
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                this.update(cx, |app, cx| app.edit_task(&id, body.clone(), cx));
            })
        };
        let (this_r, id_r) = (this.clone(), id.clone());
        let has_reminder = reminder.is_some();
        let remind = value(
            "remind",
            reminder.unwrap_or_else(|| "—".into()),
            if has_reminder { warn } else { muted },
        )
        .dropdown_menu(move |menu: PopupMenu, _, _| {
            let mut menu = menu;
            for (label, at) in reminder_presets() {
                menu = menu.item(menu_item(&this_r, &id_r, label, patch::reminder(at)));
            }
            if has_reminder {
                menu = menu.separator().item(menu_item(
                    &this_r,
                    &id_r,
                    "Remove reminder".into(),
                    patch::reminder_off(),
                ));
            }
            menu
        });
        let (this_p, id_p) = (this.clone(), id.clone());
        let due_or_today = time::due_date(task).unwrap_or(today);
        let has_repeat = repeat.is_some();
        let repeat_value = value(
            "repeat",
            repeat.unwrap_or_else(|| "—".into()),
            if has_repeat { info } else { muted },
        )
        .dropdown_menu(move |menu: PopupMenu, _, _| {
            let tz = now_local().time_zone().clone();
            let mut menu = menu;
            for kind in ["Daily", "Weekdays", "Weekly", "Monthly", "Yearly"] {
                menu = menu.item(menu_item(
                    &this_p,
                    &id_p,
                    kind.into(),
                    patch::recurrence(kind, due_or_today, &tz),
                ));
            }
            if has_repeat {
                menu = menu.separator().item(menu_item(
                    &this_p,
                    &id_p,
                    "Never repeat".into(),
                    patch::clear_recurrence(),
                ));
            }
            menu
        });

        let steps: Vec<_> = task
            .subtasks
            .iter()
            .map(|step| {
                let (task_id, step_id, done) = (id.clone(), step.id.clone(), step.is_completed);
                h_flex()
                    .id(SharedString::from(format!("step-{}", step.id)))
                    .gap_2()
                    .px_1()
                    .py_0p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .flex_none()
                            .text_color(if done { ok } else { muted })
                            .child(if done { "[x]" } else { "[ ]" }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(done, |d| d.text_color(muted))
                            .child(step.subject.clone()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_step(&task_id, &step_id, !done, cx)
                    }))
            })
            .collect();

        let (id_done, id_star, id_day, id_del) = (id.clone(), id.clone(), id.clone(), id.clone());
        let created = task
            .created_date_time
            .as_deref()
            .and_then(time::day_of)
            .map(|d| format!("created {}", time::day_label(d, today).to_lowercase()))
            .unwrap_or_default();
        // In the header of the full-width details, else in the footer.
        let mut delete = Some(
            Button::new("delete-task")
                .label("[d]elete")
                .ghost()
                .xsmall()
                .text_color(danger)
                .tooltip("Delete task (dd)")
                .accessibility_label(format!("Delete task: {}", task.subject))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let id = id_del.clone();
                    this.confirm("Delete this task?", window, cx, move |app, cx| {
                        app.delete_task(&id, cx)
                    });
                })),
        );
        let close = cx.listener(|this, _, _, cx| {
            this.close_detail(cx);
            cx.notify();
        });
        v_flex()
            .h_full()
            .map(|d| {
                if full {
                    d.flex_1().min_w_0().bg(cx.theme().background)
                } else {
                    d.w(px(380.))
                        .flex_none()
                        .border_l_1()
                        .border_color(border)
                        .bg(cx.theme().sidebar)
                }
            })
            .p_4()
            .gap_3()
            .text_sm()
            .when(full, |d| {
                d.child(
                    h_flex()
                        .justify_between()
                        .child(
                            Button::new("back")
                                .icon(IconName::ChevronLeft)
                                .label(format!("../{}", look::slug(&self.view_title())))
                                .outline()
                                .small()
                                .tooltip("Back to the list (Esc, h)")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_detail(cx);
                                    cx.notify();
                                })),
                        )
                        .children(delete.take()),
                )
            })
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(accent)
                    .child(
                        Input::new(&self.title)
                            .appearance(false)
                            .with_size(gpui_kit::component::Size::Size(px(22.))),
                    ),
            )
            .child(
                v_flex()
                    .px_3()
                    .py_2()
                    .gap_0p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(border)
                    .bg(field_bg)
                    .child(field(
                        "status:",
                        value(
                            "status",
                            if done { "done" } else { "open" }.into(),
                            if done { muted } else { ok },
                        )
                        .tooltip("Complete or reopen (x)")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_completed(&id_done, !done, cx)
                        }))
                        .into_any_element(),
                    ))
                    .child(field(
                        "due:",
                        div()
                            .w(px(180.))
                            .child(
                                DatePicker::new(&self.due)
                                    .placeholder("—")
                                    .cleanable(true)
                                    .appearance(false)
                                    .small(),
                            )
                            .into_any_element(),
                    ))
                    .child(field("remind:", remind.into_any_element()))
                    .child(field("repeat:", repeat_value.into_any_element()))
                    .child(field(
                        "my_day:",
                        value(
                            "my-day",
                            in_my_day.to_string(),
                            if in_my_day { warn } else { muted },
                        )
                        .tooltip("Add to or remove from My Day (t)")
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.toggle_my_day(&id_day, cx)),
                        )
                        .into_any_element(),
                    ))
                    .child(field(
                        "important:",
                        value(
                            "important",
                            important.to_string(),
                            if important { warn } else { muted },
                        )
                        .tooltip(important_tip(important))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_task(&id_star, patch::important(!important), cx)
                        }))
                        .into_any_element(),
                    ))
                    .when_some(list, |d, list| {
                        d.child(field(
                            "list:",
                            div().px_2().text_color(info).child(list).into_any_element(),
                        ))
                    })
                    .when_some(tag, |d, tag| {
                        d.child(field(
                            "tags:",
                            div()
                                .px_2()
                                .text_color(accent)
                                .child(tag)
                                .into_any_element(),
                        ))
                    }),
            )
            .child(heading("## steps"))
            .child(
                v_flex().gap_0p5().children(steps).child(
                    Input::new(&self.new_step)
                        .appearance(false)
                        .small()
                        .prefix(div().text_color(accent).child("+")),
                ),
            )
            .child(
                h_flex().justify_between().child(heading("## note")).child(
                    Button::new("save-note")
                        .label("save")
                        .ghost()
                        .xsmall()
                        .text_color(muted)
                        .tooltip("Save the note (it also saves when the details close)")
                        .on_click(cx.listener(|this, _, _, cx| this.save_note(cx))),
                ),
            )
            .child(
                div()
                    .pl_2()
                    .border_l_2()
                    .border_color(border)
                    .text_color(muted)
                    .child(Textarea::new(&self.note).appearance(false)),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .gap_2()
                    .when(!full, |row| {
                        row.child(
                            Button::new("close-detail")
                                .icon(IconName::Close)
                                .ghost()
                                .xsmall()
                                .tooltip("Close (Esc, h)")
                                .accessibility_label("Close details")
                                .on_click(close),
                        )
                    })
                    .child(div().flex_1().text_xs().text_color(muted).child(created))
                    .children(delete.take()),
            )
            .overflow_y_scrollbar()
            // Fades in from the right each time a task opens (keyed by its id).
            .relative()
            .with_animation(
                SharedString::from(format!("detail-{}", task.id)),
                look::slide(),
                |pane, t| pane.opacity(t).left(px(24. * (1. - t))),
            )
    }
}
