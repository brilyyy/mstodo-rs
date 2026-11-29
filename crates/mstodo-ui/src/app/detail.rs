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
        let (muted, border, field_bg) = {
            let t = cx.theme();
            (t.muted_foreground, t.border, t.background)
        };
        // `key:` then its control, like a front matter block.
        let field = |key: &'static str, control: AnyElement| {
            h_flex()
                .gap_2()
                .min_h(px(28.))
                .child(
                    div()
                        .w(px(72.))
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child(key),
                )
                // A row, so buttons keep their width and sit on the left like a value.
                .child(h_flex().flex_1().min_w_0().child(control))
        };
        let heading = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(muted)
                .child(text)
        };
        let in_my_day = task.committed_day.as_deref().and_then(time::day_of) == Some(today);
        let reminder = time::reminder_at(task).map(|at| {
            let local = at.to_zoned_datetime(now_local().time_zone().clone());
            format!(
                "Remind me at {} · {}",
                local.strftime("%H:%M"),
                time::day_label(local.date(), today)
            )
        });
        let repeat = task.recurrence_type().map(|k| format!("Repeats {k}"));

        let steps: Vec<_> = task
            .subtasks
            .iter()
            .map(|step| {
                let (task_id, step_id, done) = (id.clone(), step.id.clone(), step.is_completed);
                Checkbox::new(SharedString::from(format!("step-{}", step.id)))
                    .checked(done)
                    .label(step.subject.clone())
                    .on_click(cx.listener(move |this, done: &bool, _, cx| {
                        this.set_step(&task_id, &step_id, *done, cx)
                    }))
            })
            .collect();

        let menu_item = |this: &Entity<Self>, id: &str, label: String, body: Value| {
            let (this, id) = (this.clone(), id.to_string());
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                this.update(cx, |app, cx| app.edit_task(&id, body.clone(), cx));
            })
        };
        let (this_r, id_r) = (this.clone(), id.clone());
        let has_reminder = reminder.is_some();
        let remind = Button::new("remind")
            .icon(IconName::Bell)
            .label(reminder.unwrap_or_else(|| "Remind me".into()))
            .ghost()
            .small()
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
        let repeat_button = Button::new("repeat")
            .icon(IconName::Calendar)
            .label(repeat.unwrap_or_else(|| "Repeat".into()))
            .ghost()
            .small()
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

        let (id_done, id_star, id_day, id_del) = (id.clone(), id.clone(), id.clone(), id.clone());
        let important = task.is_important();
        let created = task
            .created_date_time
            .as_deref()
            .and_then(time::day_of)
            .map(|d| format!("Created {}", time::day_label(d, today)))
            .unwrap_or_default();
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
                    d.w(px(360.))
                        .flex_none()
                        .border_l_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().sidebar)
                }
            })
            .p_3()
            .gap_3()
            .when(full, |d| {
                d.child(
                    h_flex().child(
                        Button::new("back")
                            .icon(IconName::ChevronLeft)
                            .label(format!("../{}", self.view_title()))
                            .ghost()
                            .small()
                            .tooltip("Back to the list (Esc)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_detail(cx);
                                cx.notify();
                            })),
                    ),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Checkbox::new("detail-done")
                            .checked(task.is_completed())
                            .accessibility_label(format!("Done: {}", task.subject))
                            .on_click(cx.listener(move |this, done: &bool, _, cx| {
                                this.set_completed(&id_done, *done, cx)
                            })),
                    )
                    .child(
                        div().flex_1().font_weight(FontWeight::BOLD).child(
                            Input::new(&self.title)
                                .appearance(false)
                                .with_size(gpui_kit::component::Size::Size(px(22.))),
                        ),
                    )
                    .child(
                        Button::new("detail-star")
                            .icon(if important {
                                IconName::StarFill
                            } else {
                                IconName::Star
                            })
                            .ghost()
                            .small()
                            .tooltip(important_tip(important))
                            .accessibility_label(format!(
                                "{}: {}",
                                important_tip(important),
                                task.subject
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit_task(&id_star, patch::important(!important), cx)
                            })),
                    ),
            )
            .child(
                v_flex()
                    .p_2()
                    .gap_0p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(border)
                    .bg(field_bg)
                    .child(field(
                        "my_day:",
                        Button::new("my-day")
                            .icon(IconName::Sun)
                            .label(if in_my_day {
                                "Added to My Day"
                            } else {
                                "Add to My Day"
                            })
                            .ghost()
                            .small()
                            .selected(in_my_day)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_my_day(&id_day, cx)),
                            )
                            .into_any_element(),
                    ))
                    .child(field("remind:", remind.into_any_element()))
                    .child(field(
                        "due:",
                        DatePicker::new(&self.due)
                            .placeholder("Add due date")
                            .cleanable(true)
                            .small()
                            .into_any_element(),
                    ))
                    .child(field("repeat:", repeat_button.into_any_element())),
            )
            .child(heading("## steps"))
            .child(
                v_flex()
                    .gap_1()
                    .pl_1()
                    .children(steps)
                    .child(Input::new(&self.new_step).small().prefix(IconName::Plus)),
            )
            .child(heading("## note"))
            .child(
                v_flex().gap_1().child(Textarea::new(&self.note)).child(
                    Button::new("save-note")
                        .label("Save note")
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| this.save_note(cx))),
                ),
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
                                .small()
                                .tooltip("Close (Esc)")
                                .accessibility_label("Close details")
                                .on_click(close),
                        )
                    })
                    .child(div().flex_1().text_xs().text_color(muted).child(created))
                    .child(
                        Button::new("delete-task")
                            .icon(IconName::Delete)
                            .ghost()
                            .small()
                            .tooltip("Delete task")
                            .accessibility_label(format!("Delete task: {}", task.subject))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let id = id_del.clone();
                                this.confirm("Delete this task?", window, cx, move |app, cx| {
                                    app.delete_task(&id, cx)
                                });
                            })),
                    ),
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
