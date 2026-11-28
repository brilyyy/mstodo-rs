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
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("mstodo"),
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
