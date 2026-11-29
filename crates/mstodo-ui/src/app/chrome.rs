//! The title bar and the narrow layout's sidebar drawer.

use super::*;

impl TodoApp {
    pub(super) fn render_title_bar(
        &self,
        layout: Layout,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let open = self.drawer_open;
        let pinned = self.pinned;
        TitleBar::new().child(
            h_flex()
                .flex_1()
                .pr_2()
                .gap_1()
                .justify_between()
                .child(
                    h_flex()
                        .gap_1()
                        .when(layout == Layout::Narrow, |d| {
                            d.child(
                                Button::new("lists")
                                    .icon(if open {
                                        IconName::PanelLeftClose
                                    } else {
                                        IconName::PanelLeftOpen
                                    })
                                    .ghost()
                                    .small()
                                    .tooltip(if open {
                                        "Hide lists (Ctrl+B)"
                                    } else {
                                        "Show lists (Ctrl+B)"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.drawer_open = !this.drawer_open;
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            h_flex()
                                .gap_2()
                                .text_sm()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child("mstodo"))
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("~/{}", self.view_title())),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            Button::new("about")
                                .icon(IconName::Info)
                                .ghost()
                                .small()
                                .tooltip("About mstodo")
                                .accessibility_label("About mstodo")
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.show_about(window, cx)),
                                ),
                        )
                        .child(
                            Button::new("settings")
                                .icon(IconName::Settings)
                                .ghost()
                                .small()
                                .tooltip("Settings (Ctrl+,)")
                                .accessibility_label("Settings")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.show_settings(window, cx)
                                })),
                        )
                        .when(cfg!(target_os = "macos"), |d| {
                            d.child(
                                Button::new("pin")
                                    .icon(if pinned {
                                        assets::IconName::PinOff
                                    } else {
                                        assets::IconName::Pin
                                    })
                                    .ghost()
                                    .small()
                                    .selected(pinned)
                                    .tooltip(if pinned {
                                        "Unpin from top"
                                    } else {
                                        "Keep on top"
                                    })
                                    .accessibility_label("Keep window on top")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.pinned = !this.pinned;
                                        #[cfg(target_os = "macos")]
                                        look::set_always_on_top(window, this.pinned);
                                        #[cfg(not(target_os = "macos"))]
                                        let _ = window;
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        )
    }

    /// Bottom bar like an editor's: the keyboard mode as a pill, sync state, the main shortcuts.
    pub(super) fn render_status_bar(
        &self,
        layout: Layout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Typing in a field: the letter keys type, they don't act.
        let mode = if self.focus.contains_focused(window, cx) && !self.focus.is_focused(window) {
            "INSERT"
        } else if self.lists_focus {
            "LISTS"
        } else {
            "NORMAL"
        };
        let update = self.update.as_ref().map(|r| {
            let url = r.download_url().to_string();
            Button::new("update")
                .label(format!("⬆ {}", r.tag_name))
                .primary()
                .xsmall()
                .tooltip("A new version is out: download it")
                .on_click(move |_, _, cx| cx.open_url(&url))
        });
        let t = cx.theme();
        let (pill_bg, pill_fg, bg, border, muted) = (
            t.primary,
            t.primary_foreground,
            t.title_bar,
            t.border,
            t.muted_foreground,
        );
        let hints = if layout == Layout::Narrow {
            ": cmd  ? help"
        } else {
            "j/k move  x done  e edit  h/l pane  : cmd  ? help"
        };
        h_flex()
            .w_full()
            .flex_none()
            .h(px(26.))
            .pr_2()
            .gap_2()
            .items_center()
            .text_xs()
            .bg(bg)
            .border_t_1()
            .border_color(border)
            .child(
                div()
                    .h_full()
                    .px_3()
                    .flex()
                    .items_center()
                    .bg(pill_bg)
                    .text_color(pill_fg)
                    .font_weight(FontWeight::BOLD)
                    .child(mode),
            )
            .child(div().flex_1().min_w_0().child(self.status_line(cx)))
            .children(update)
            .child(div().flex_none().text_color(muted).child(hints))
    }

    /// The sidebar over the content of a narrow window; a click beside it closes it.
    pub(super) fn render_drawer(&self, today: Date, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .id("scrim")
                    .absolute()
                    .size_full()
                    .occlude()
                    .bg(black().opacity(0.4))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.drawer_open = false;
                        cx.notify();
                    }))
                    .with_animation("scrim", look::slide(), |scrim, t| scrim.opacity(t)),
            )
            .child(
                // Shadow: the drawer is the one surface above the content.
                h_flex()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .shadow_lg()
                    .child(self.render_sidebar(today, cx))
                    .with_animation("drawer", look::slide(), |drawer, t| {
                        drawer.left(px(-280. * (1. - t)))
                    }),
            )
    }
}
