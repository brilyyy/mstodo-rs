//! The sidebar: status line, smart lists, the user's lists.

use super::*;
use gpui_kit::component::Theme;
use mstodo_core::highlight::Hue;

impl TodoApp {
    pub(super) fn view_title(&self) -> String {
        self.title_of(&self.view)
    }

    pub(super) fn title_of(&self, view: &View) -> String {
        match view {
            View::MyDay => "My Day".into(),
            View::Important => "Important".into(),
            View::Planned => "Planned".into(),
            View::Folder(id) => self
                .store
                .folder(id)
                .map(|f| f.name.clone())
                .unwrap_or_default(),
        }
    }

    /// No token after a while, or connecting failed: the page may wait on something the host
    /// rule did not catch (an unknown consent screen), so let the user look at it.
    pub(super) fn offer_sign_in(&self) -> bool {
        let waiting = self
            .connecting
            .is_some_and(|at| at.elapsed() >= SIGN_IN_HINT_AFTER);
        let failed = self.session.is_none() && matches!(self.status, Status::Error(_));
        self.signin.as_ref().is_some_and(|s| !s.showing()) && (waiting || failed)
    }

    pub(super) fn status_line(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, error) = match &self.status {
            Status::Connecting => ("Connecting…".to_string(), false),
            Status::Syncing => ("Syncing…".to_string(), false),
            Status::Synced(at) => {
                let local = at.to_zoned_datetime(now_local().time_zone().clone());
                (format!("● synced {}", local.strftime("%H:%M")), false)
            }
            Status::Error(e) => (e.clone(), true),
        };
        let text = match self.outbox.len() {
            0 => text,
            n => format!("{text} · {n} waiting to sync"),
        };
        let color = if error {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        h_flex()
            .gap_2()
            .text_xs()
            .child(div().flex_1().text_color(color).child(text))
            .when(self.offer_sign_in(), |d| {
                d.child(
                    Button::new("show-sign-in")
                        .label("Show sign-in page")
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(signin) = &mut this.signin {
                                signin.reveal();
                            }
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("sync")
                    .icon(IconName::RefreshCw)
                    .ghost()
                    .xsmall()
                    .tooltip("Sync now (Ctrl+R)")
                    .accessibility_label("Sync now")
                    .on_click(cx.listener(|this, _, _, cx| this.sync(cx))),
            )
    }

    /// One row of the sidebar: icon, name, open count. The active one is filled.
    pub(super) fn nav_row(
        &self,
        label: String,
        view: View,
        today: Date,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let (accent, accent_fg, hover, muted, bar) = (
            theme.sidebar_accent,
            theme.sidebar_accent_foreground,
            theme.list_hover,
            theme.muted_foreground,
            titles::legible(theme, theme.primary, 0.),
        );
        let icon = self.view_icon(&view, theme);
        let count = self.store.count(&view, today);
        let active = self.view == view;
        let id = match &view {
            View::MyDay => "nav-my-day".to_string(),
            View::Important => "nav-important".to_string(),
            View::Planned => "nav-planned".to_string(),
            View::Folder(id) => format!("nav-{id}"),
        };
        h_flex()
            .id(SharedString::from(id))
            .h(px(34.))
            .flex_none()
            .px_2()
            .gap_2()
            .items_center()
            .rounded_sm()
            .border_l_2()
            .border_color(if active { bar } else { transparent_black() })
            .cursor_pointer()
            .text_sm()
            .when(active, |d| {
                d.bg(accent)
                    .text_color(accent_fg)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!active, |d| d.text_color(muted).hover(move |s| s.bg(hover)))
            .child(icon.small())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(look::slug(&label)),
            )
            .when(count > 0, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(if active { bar } else { muted })
                        .child(count.to_string()),
                )
            })
            .on_click(
                cx.listener(move |this, _, window, cx| this.select_view(view.clone(), window, cx)),
            )
    }

    /// A list of the user's: drag it to sort, right-click for move and delete.
    pub(super) fn list_row(
        &self,
        index: usize,
        total: usize,
        folder: &Folder,
        today: Date,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, name) = (folder.id.clone(), folder.name.clone());
        let drop_hint = cx.theme().ring.opacity(0.3);
        let this = cx.entity();
        self.nav_row(name.clone(), View::Folder(id.clone()), today, cx)
            .on_drag(
                ListDrag {
                    id: id.clone(),
                    name,
                },
                |drag, _, _, cx| cx.new(|_| drag.clone()),
            )
            .drag_over::<ListDrag>(move |style, _, _, _| style.bg(drop_hint))
            .on_drop(cx.listener(move |this, drag: &ListDrag, _, cx| {
                this.move_list_to(&drag.id, index, cx)
            }))
            .context_menu(move |menu, window, cx| {
                let step = |label: &'static str, disabled: bool, to: usize| {
                    let (this, id) = (this.clone(), id.clone());
                    PopupMenuItem::new(label)
                        .disabled(disabled)
                        .on_click(move |_, _, cx| {
                            this.update(cx, |app, cx| app.move_list_to(&id, to, cx));
                        })
                };
                let (this_d, id_d) = (this.clone(), id.clone());
                let (this_i, id_i) = (this.clone(), id.clone());
                menu.submenu("Icon", window, cx, move |menu, window, _| {
                    let mut menu = menu
                        .scrollable(true)
                        .max_h(window.viewport_size().height * 0.6);
                    for (name, icon) in crate::assets::LIST_ICONS {
                        let (this, id) = (this_i.clone(), id_i.clone());
                        menu = menu.item(PopupMenuItem::new(name).icon(icon).on_click(
                            move |_, _, cx| {
                                this.update(cx, |app, cx| app.set_list_icon(&id, name, cx));
                            },
                        ));
                    }
                    menu
                })
                .separator()
                .item(step("Move up", index == 0, index.saturating_sub(1)))
                .item(step("Move down", index + 1 >= total, index + 1))
                .separator()
                .item(
                    PopupMenuItem::new("Delete list")
                        .icon(IconName::Delete)
                        .on_click(move |_, window, cx| {
                            let id = id_d.clone();
                            this_d.update(cx, |app, cx| {
                                app.confirm("Delete this list?", window, cx, move |app, cx| {
                                    app.delete_list(id.clone(), cx)
                                })
                            });
                        }),
                )
            })
            .into_any_element()
    }

    /// A view's icon in its colour, the same in the sidebar, the palette and the list's header.
    /// Each keeps one colour of the theme's palette; a list's comes from its name.
    pub(super) fn view_icon(&self, view: &View, theme: &Theme) -> Icon {
        let (icon, hue): (Icon, Hue) = match view {
            View::MyDay => (IconName::Sun.into(), Hue::Yellow),
            View::Important => (IconName::Star.into(), Hue::Red),
            View::Planned => (IconName::Calendar.into(), Hue::Blue),
            View::Folder(id) => {
                let hue = highlight::hue(&self.title_of(view));
                let icon: Icon = match self.store.folder(id) {
                    Some(f) if f.is_default_folder => IconName::Inbox.into(),
                    Some(f) if f.folder_type.as_deref() == Some(Folder::FLAGGED_EMAIL) => {
                        IconName::Bell.into()
                    }
                    _ if id == Folder::PLANNER => IconName::CircleCheck.into(),
                    _ => crate::assets::list_icon(self.ui.list_icons.get(id).map(String::as_str))
                        .into(),
                };
                (icon, hue)
            }
        };
        icon.text_color(titles::legible(theme, titles::hue_color(hue, theme), 0.))
    }

    fn set_list_icon(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        if name == "list" {
            self.ui.list_icons.remove(id);
        } else {
            self.ui.list_icons.insert(id.into(), name.into());
        }
        self.save_ui();
        cx.notify();
    }

    pub(super) fn render_sidebar(&self, today: Date, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, fg, border, muted, accent) = {
            let t = cx.theme();
            (
                t.sidebar,
                t.sidebar_foreground,
                t.sidebar_border,
                t.muted_foreground,
                titles::legible(t, t.primary, 0.),
            )
        };
        // Smart lists, then the service's and the user's lists, a rule between those two.
        let rule = || div().h(px(1.)).mx_2().my_2().bg(border);
        let head = |text: &'static str| {
            div()
                .px_2()
                .pt_3()
                .pb_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(muted)
                .child(text)
        };
        let smart = [
            ("My Day", View::MyDay),
            ("Important", View::Important),
            ("Planned", View::Planned),
        ]
        .map(|(label, view)| {
            self.nav_row(label.into(), view, today, cx)
                .into_any_element()
        });
        let system: Vec<AnyElement> = self
            .store
            .system_folders()
            .into_iter()
            .map(|f| {
                self.nav_row(f.name.clone(), View::Folder(f.id.clone()), today, cx)
                    .into_any_element()
            })
            .collect();
        let custom = self.store.custom_folders();
        let total = custom.len();
        let custom: Vec<AnyElement> = custom
            .into_iter()
            .enumerate()
            .map(|(i, f)| self.list_row(i, total, f, today, cx))
            .collect();
        v_flex()
            .w(px(260.))
            .h_full()
            .flex_none()
            .bg(bg)
            .text_color(fg)
            .border_r_1()
            .border_color(border)
            .child(
                v_flex()
                    .id("sidebar-lists")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .gap_0p5()
                    .overflow_y_scroll()
                    .track_scroll(&self.lists_scroll)
                    .child(head("SMART"))
                    .children(smart)
                    .child(head("LISTS"))
                    .children(system)
                    .when(!custom.is_empty(), |d| d.child(rule()).children(custom))
                    .vertical_scrollbar(&self.lists_scroll),
            )
            .child(
                div().px_2().py_2().child(
                    Input::new(&self.new_list)
                        .appearance(false)
                        .small()
                        .prefix(div().text_color(accent).child("+")),
                ),
            )
    }
}
