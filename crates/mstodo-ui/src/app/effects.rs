//! What the logic asks the window to do. The logic has no `Tx`; it queues these, and the UI
//! layer applies them after each handler (`ui::fx`).

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Focus the element with this key (a text input).
    Focus(&'static str),
    Quit,
    /// Bring the window up (the tray, a second launch).
    Show,
    Minimize,
    Opacity(f32),
    AlwaysOnTop(bool),
    OpenUrl(String),
    ScrollTo(String),
}

#[derive(Default)]
pub struct Effects(Vec<Effect>);

impl Effects {
    pub fn push(&mut self, effect: Effect) {
        self.0.push(effect);
    }

    pub fn take(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.0)
    }
}
