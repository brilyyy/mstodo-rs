//! About, look (theme, window state) and the settings dialog.

use super::*;

impl TodoApp {
    pub(super) fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.open_dialog(cx, move |dialog, window, cx| {
            let muted = cx.theme().muted_foreground;
            let line = |text: &'static str| div().text_sm().text_color(muted).child(text);
            dialog
                .width(px(440.))
                .max_w(dialog_max_width(window))
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            h_flex()
                                .gap_3()
                                .child(
                                    img(crate::assets::LOGO)
                                        .size(px(96.))
                                        .flex_none(),
                                )
                                .child(
                                    v_flex()
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child("mstodo"),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(muted)
                                                .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
                                        )
                                        .child(div().text_sm().text_color(muted).child("by brilyyy")),
                                ),
                        )
                        .child(div().child("A native Microsoft To Do client written in Rust with GPUI."))
                        .child(line("It uses the same service as the To Do web app. Not affiliated with or endorsed by Microsoft."))
                        .child(line("License: MIT")),
                )
        });
    }

    // ---- look ----

    pub(super) fn apply_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fade = None;
        self.opacity = look::target_opacity(&self.ui, window.is_window_active());
        look::apply(&self.ui, self.opacity, window, cx);
    }

    /// Focus changed: ease the opacity to its new target instead of jumping.
    pub(super) fn fade_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        const STEPS: u32 = 10;
        let (from, to) = (
            self.opacity,
            look::target_opacity(&self.ui, window.is_window_active()),
        );
        self.fade = Some(cx.spawn_in(window, async move |this, cx| {
            for i in 1..=STEPS {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(15))
                    .await;
                let t = i as f32 / STEPS as f32;
                let done = this.update_in(cx, |this, window, cx| {
                    this.opacity = from + (to - from) * (1. - (1. - t).powi(2));
                    look::apply(&this.ui, this.opacity, window, cx);
                });
                if done.is_err() {
                    return;
                }
            }
        }));
    }

    /// User and kitty themes are read off the UI thread; registering them re-applies the look
    /// through the `ThemeRegistry` observer, so a saved theme name takes effect then.
    pub(super) fn load_themes(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let sources = cx
                .background_executor()
                .spawn(async { look::theme_sources() })
                .await;
            this.update(cx, |app, cx| {
                let registry = ThemeRegistry::global_mut(cx);
                for (origin, json) in &sources.sets {
                    if let Err(e) = registry.load_themes_from_str(json) {
                        log::warn!("theme file {origin} ignored: {e}");
                    }
                }
                app.kitty_themes = Some(sources.kitty);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Remember the size; it is written once resizing has paused (`tick`), not on every frame of a drag.
    pub(super) fn on_window_bounds(&mut self, window: &Window) {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (bounds, false),
            WindowBounds::Maximized(restore) => (restore, true),
            // Leaving fullscreen goes back to what was saved before.
            WindowBounds::Fullscreen(_) => return,
        };
        let seen = WindowState {
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
            maximized,
        };
        if self.window_state != Some(seen) {
            self.window_state = Some(seen);
            self.window_dirty = Some(Instant::now());
        }
    }

    /// Write the size now if it changed since the last write.
    pub(super) fn save_window_state(&mut self) {
        self.window_dirty = None;
        if let (Some(path), Some(state)) = (window_state::default_path(), self.window_state)
            && let Err(e) = window_state::save(&path, &state)
        {
            log::warn!("saving {}: {e}", path.display());
        }
    }

    /// Quit, after saving what a resize left unwritten.
    pub(super) fn quit(&mut self, cx: &mut Context<Self>) {
        if self.window_dirty.is_some() {
            self.save_window_state();
        }
        cx.quit();
    }

    pub(super) fn save_ui(&self) {
        if let Some(path) = self.ui_path.clone() {
            let ui = self.ui.clone();
            std::thread::spawn(move || {
                if let Err(e) = ui_settings::save(&path, &ui) {
                    log::warn!("saving {}: {e}", path.display());
                }
            });
        }
    }

    /// A Select over `choices` (label, value); picking one stores it with `set` and applies it.
    pub(super) fn picker<T: Clone + PartialEq + 'static>(
        &mut self,
        choices: Vec<(SharedString, T)>,
        current: &T,
        searchable: bool,
        set: fn(&mut UiSettings, T),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Picker {
        let labels: Vec<SharedString> = choices.iter().map(|(label, _)| label.clone()).collect();
        let at = choices.iter().position(|(_, v)| v == current);
        let state = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(labels),
                at.map(IndexPath::new),
                window,
                cx,
            )
            .searchable(searchable)
        });
        self.settings_subscriptions.push(cx.subscribe_in(
            &state,
            window,
            move |this, _, event: &SelectEvent<SearchableVec<SharedString>>, window, cx| {
                let SelectEvent::Confirm(Some(label)) = event else {
                    return;
                };
                if let Some((_, value)) = choices.iter().find(|(l, _)| l == label) {
                    set(&mut this.ui, value.clone());
                    this.save_ui();
                    this.apply_look(window, cx);
                }
            },
        ));
        state
    }

    /// A Slider over `min..=max` by `step`: dragging applies at once, releasing saves.
    pub(super) fn slider(
        &mut self,
        (min, max, step): (f32, f32, f32),
        current: f32,
        set: fn(&mut UiSettings, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SliderState> {
        let state = cx.new(|_| {
            SliderState::new()
                .min(min)
                .max(max)
                .step(step)
                .default_value(current)
        });
        self.settings_subscriptions.push(cx.subscribe_in(
            &state,
            window,
            move |this, _, event: &SliderEvent, window, cx| {
                let (SliderEvent::Change(SliderValue::Single(v))
                | SliderEvent::Release(SliderValue::Single(v))) = *event
                else {
                    return;
                };
                set(&mut this.ui, v);
                this.apply_look(window, cx);
                if matches!(event, SliderEvent::Release(_)) {
                    this.save_ui();
                }
            },
        ));
        state
    }

    pub(super) fn show_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_subscriptions.clear();
        let ui = self.ui.clone();
        let mut themes: Vec<(SharedString, String)> = vec![
            ("Follow the system".into(), ui_settings::SYSTEM.into()),
            ("Light".into(), ui_settings::LIGHT.into()),
            ("Dark".into(), ui_settings::DARK.into()),
        ];
        themes.extend(look::custom_themes(cx).into_iter().map(|(name, dark)| {
            let mode = if dark { "dark" } else { "light" };
            (format!("{name} ({mode})").into(), name.to_string())
        }));
        let mut fonts: Vec<(SharedString, Option<String>)> = vec![("Theme default".into(), None)];
        fonts.extend(
            window
                .text_system()
                .all_font_names()
                .into_iter()
                .filter(|name| !name.starts_with('.'))
                .map(|name| (name.clone().into(), Some(name))),
        );
        let lists: Vec<(SharedString, Option<String>)> = self
            .store
            .nav_views()
            .into_iter()
            .map(|v| (self.title_of(&v).into(), Store::view_key(&v)))
            .collect();
        let pickers = [
            (
                "Theme",
                self.picker(themes, &ui.theme, true, |s, v| s.theme = v, window, cx),
            ),
            (
                "Default list",
                self.picker(
                    lists,
                    &ui.default_list,
                    false,
                    |s, v| s.default_list = v,
                    window,
                    cx,
                ),
            ),
            (
                "Font",
                self.picker(fonts, &ui.font, true, |s, v| s.font = v, window, cx),
            ),
            (
                "Updates",
                self.picker(
                    vec![
                        ("Check GitHub for a new version at startup".into(), true),
                        ("Never check".into(), false),
                    ],
                    &ui.check_updates,
                    false,
                    |s, v| s.check_updates = v,
                    window,
                    cx,
                ),
            ),
        ];
        let sizes = ui_settings::FONT_SIZES;
        let text_size = self.slider(
            (sizes[0], sizes[sizes.len() - 1], 1.),
            ui.font_size,
            |s, v| s.font_size = v,
            window,
            cx,
        );
        let opacity = self.slider(
            (0., 100., ui_settings::OPACITY_STEP),
            f32::from(ui.unfocused_opacity),
            |s, v| s.unfocused_opacity = v.round() as u8,
            window,
            cx,
        );
        let themes_dir = ui_settings::themes_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let theme_note = match self.kitty_themes {
            None => "Loading kitty themes…".to_string(),
            Some(0) => "Couldn't download kitty's theme collection. Check the connection \
                        and reopen the app."
                .to_string(),
            Some(n) => format!("{n} kitty themes. Your own theme JSON files go in {themes_dir}"),
        };
        window.open_dialog(cx, move |dialog, window, cx| {
            let muted = cx.theme().muted_foreground;
            let note = |text: String| div().text_xs().text_color(muted).child(text);
            let fields = pickers.iter().map(|(label, state)| {
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(*label),
                    )
                    .child(
                        Select::new(state)
                            .accessibility_label(*label)
                            .search_placeholder(format!("Search {}", label.to_lowercase())),
                    )
                    .when(*label == "Theme", |d| d.child(note(theme_note.clone())))
            });
            let value = |state: &Entity<SliderState>| match state.read(cx).value() {
                SliderValue::Single(v) | SliderValue::Range(_, v) => v,
            };
            let size_label = format!("Text size: {} px", value(&text_size));
            let opacity_label = match value(&opacity) {
                100. => "Opacity while another window has focus: off".to_string(),
                v => format!("Opacity while another window has focus: {v}%"),
            };
            let slider_field = |label: String, state: &Entity<SliderState>| {
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(label.clone()),
                    )
                    .child(Slider::new(state).accessibility_label(label))
            };
            dialog
                .title("Settings")
                .width(px(440.))
                .max_w(dialog_max_width(window))
                .child(
                    v_flex()
                        .gap_4()
                        .children(fields)
                        .child(slider_field(size_label, &text_size))
                        .child(slider_field(opacity_label, &opacity)),
                )
        });
    }
}
