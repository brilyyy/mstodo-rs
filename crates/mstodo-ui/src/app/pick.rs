//! The settings dialog's choosers: what each can pick, what is picked now, what a pick does.

use super::model::PickKind;
use super::themes;
use super::{Dialog, Inputs, State};
use mstodo_core::Store;
use mstodo_core::ui_settings::{self, FONT_SIZES, OPACITY_STEP};

enum Value {
    Theme(String),
    List(Option<String>),
    Font(Option<String>),
    Updates(bool),
}

pub struct PickOption {
    /// Position among all options, whatever the filter hides.
    pub index: usize,
    pub label: String,
    pub current: bool,
}

impl PickKind {
    pub fn title(self) -> &'static str {
        match self {
            PickKind::Theme => "Theme",
            PickKind::DefaultList => "Default list",
            PickKind::Font => "Font",
            PickKind::Updates => "Updates",
        }
    }
}

impl State {
    fn pick_values(&self, kind: PickKind) -> Vec<(String, Value)> {
        match kind {
            PickKind::Theme => {
                let mut all = vec![
                    (
                        "Follow the system".to_string(),
                        Value::Theme(ui_settings::SYSTEM.into()),
                    ),
                    ("Light".into(), Value::Theme(ui_settings::LIGHT.into())),
                    ("Dark".into(), Value::Theme(ui_settings::DARK.into())),
                ];
                all.extend(
                    themes::choices(&self.themes)
                        .into_iter()
                        .map(|(name, dark)| {
                            let mode = if dark { "dark" } else { "light" };
                            (format!("{name} ({mode})"), Value::Theme(name))
                        }),
                );
                all
            }
            PickKind::DefaultList => self
                .store
                .nav_views()
                .into_iter()
                .map(|v| (self.title_of(&v), Value::List(Store::view_key(&v))))
                .collect(),
            PickKind::Font => {
                let mut all = vec![("Theme default".to_string(), Value::Font(None))];
                all.extend(
                    rune::text::installed_families()
                        .iter()
                        .map(|family| family.name().to_string())
                        .filter(|name| !name.starts_with('.'))
                        .map(|name| (name.clone(), Value::Font(Some(name)))),
                );
                all
            }
            PickKind::Updates => vec![
                ("Auto check".to_string(), Value::Updates(true)),
                ("Never check".to_string(), Value::Updates(false)),
            ],
        }
    }

    fn is_current(&self, value: &Value) -> bool {
        match value {
            Value::Theme(name) => &self.ui.theme == name,
            Value::List(key) => &self.ui.default_list == key,
            Value::Font(name) => &self.ui.font == name,
            Value::Updates(on) => self.ui.check_updates == *on,
        }
    }

    /// The options the search leaves.
    pub fn pick_options(&self, kind: PickKind) -> Vec<PickOption> {
        let query = Inputs::typed(&self.inputs.palette).to_lowercase();
        self.pick_values(kind)
            .into_iter()
            .enumerate()
            .filter(|(_, (label, _))| label.to_lowercase().contains(&query))
            .map(|(index, (label, value))| PickOption {
                index,
                current: self.is_current(&value),
                label,
            })
            .collect()
    }

    /// What the setting is now, as its row in the settings dialog shows it.
    pub fn setting_label(&self, kind: PickKind) -> String {
        self.pick_values(kind)
            .into_iter()
            .find(|(_, v)| self.is_current(v))
            .map(|(label, _)| label)
            .unwrap_or_else(|| match kind {
                PickKind::Theme => self.ui.theme.clone(),
                PickKind::Font => self.ui.font.clone().unwrap_or_default(),
                _ => String::new(),
            })
    }

    pub fn open_pick(&mut self, kind: PickKind) {
        self.dialog = Dialog::Pick(kind);
        self.palette.at = 0;
        self.inputs.palette.replace_text("");
    }

    /// Apply option `index` and go back to the settings.
    pub fn pick(&mut self, kind: PickKind, index: usize) {
        let Some((_, value)) = self.pick_values(kind).into_iter().nth(index) else {
            return;
        };
        self.set_ui(|ui| match value {
            Value::Theme(name) => ui.theme = name,
            Value::List(key) => ui.default_list = key,
            Value::Font(name) => ui.font = name,
            Value::Updates(on) => ui.check_updates = on,
        });
        self.dialog = Dialog::Settings;
    }

    /// The text-size stepper: one pixel at a time within the allowed sizes.
    pub fn adjust_font_size(&mut self, delta: f32) {
        let (lo, hi) = (FONT_SIZES[0], FONT_SIZES[FONT_SIZES.len() - 1]);
        self.set_ui(|ui| ui.font_size = (ui.font_size + delta).clamp(lo, hi));
    }

    /// The unfocused-opacity stepper, in percent.
    pub fn adjust_opacity(&mut self, delta: i8) {
        self.set_ui(|ui| {
            let next = f32::from(ui.unfocused_opacity) + f32::from(delta) * OPACITY_STEP;
            ui.unfocused_opacity = next.clamp(0., 100.) as u8;
        });
    }

    /// The note under the theme row: how many kitty themes, or where to put your own.
    pub fn theme_note(&self) -> String {
        let dir = ui_settings::themes_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        match self.kitty_themes {
            None => "Loading kitty themes…".into(),
            Some(0) => "Couldn't download kitty's theme collection. Check the connection and reopen the app.".into(),
            Some(n) => format!("{n} kitty themes. Your own theme JSON files go in {dir}"),
        }
    }
}

impl State {
    /// Enter in a chooser: take the option under the keyboard.
    pub fn pick_run(&mut self) {
        let Dialog::Pick(kind) = self.dialog else {
            return;
        };
        let options = self.pick_options(kind);
        if let Some(option) = options.get(self.palette.at.min(options.len().saturating_sub(1))) {
            let index = option.index;
            self.pick(kind, index);
        }
    }
}
