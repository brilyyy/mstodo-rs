//! The app without a window: what is shown, what the keyboard acts on, edits, sync. The UI layer
//! (`crate::ui`) only reads this and calls its methods.

pub mod choices;
pub mod clock;
mod edits;
pub mod effects;
pub mod jobs;
pub mod keys;
mod lists;
mod mcp;
pub mod model;
mod nav;
pub mod palette;
pub mod pick;
pub mod scenes;
mod settings;
mod sync;
pub mod themes;
mod tick;
pub mod view;

pub use effects::{Effect, Effects};
pub use jobs::Jobs;
pub use model::{Confirm, Dialog, Entry, Inputs, Notice, PaletteState, PickKind, Status};
pub use tick::TICK;

use crate::platform::instance::Command;
use crate::platform::signin::SignIn;
use jiff::Timestamp;
use mstodo_api::{Broker, RealtimeEvent};
use mstodo_core::ui_settings::{self, UiSettings};
use mstodo_core::update::Release;
use mstodo_core::window_state::WindowState;
use mstodo_core::{Outbox, Pending, Session, Store, View, outbox, snapshot};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Instant;

/// Task ids in screen order, each with whether it sits in the completed section.
pub type Shown = Vec<(String, bool)>;

/// After this long without a token, the status line offers to show the sign-in page.
pub const SIGN_IN_HINT_AFTER: std::time::Duration = std::time::Duration::from_secs(20);

pub struct State {
    pub store: Store,
    pub session: Option<Arc<Session>>,
    /// The To Do page that hands over tokens; made once, lives as long as the window.
    pub signin: Option<SignIn>,
    /// Its token feed while no session holds it (before the first connect, after a failed one).
    broker: Option<Broker>,
    connecting: Option<Instant>,
    pub status: Status,
    pub view: View,
    /// The task whose detail pane is open.
    pub selected: Option<String>,
    /// The task the keyboard acts on (ring on its row); not the same as `selected`.
    pub cursor: Option<String>,
    realtime: Option<mpsc::Receiver<RealtimeEvent>>,
    last_sync: Option<Timestamp>,
    sync_due: Option<Instant>,
    retry_secs: u64,
    syncing: bool,
    /// Task edits not confirmed yet: one request in flight per task, later ones merged.
    pending: Pending,
    /// Changes made offline, sent in order once the server answers (`outbox.json`).
    outbox: Outbox,
    outbox_path: Option<PathBuf>,
    last_drain: Option<Instant>,
    /// Rows keep their screen order and section until this moment after a click.
    frozen: Option<(View, Shown, Instant)>,
    pub open_expanded: bool,
    pub done_expanded: bool,
    /// Only tasks whose `prefix:` badge is this (lowercase); cleared by Esc and by changing view.
    pub prefix_filter: Option<String>,
    reminders_checked: Timestamp,
    snapshot: Option<PathBuf>,
    pub inputs: Inputs,
    pub ui: UiSettings,
    ui_path: Option<PathBuf>,
    window_state: Option<WindowState>,
    window_dirty: Option<Instant>,
    pub drawer_open: bool,
    /// `h` moved the keyboard to the lists: j/k change the list until `l` or Esc.
    pub lists_focus: bool,
    /// A newer release than this build, found by the update check.
    pub update: Option<Release>,
    /// macOS: the window floats above the others (the pin button; not saved).
    pub pinned: bool,
    /// How many kitty themes were found; none while they load.
    pub kitty_themes: Option<usize>,
    /// Every theme found on this machine, loaded off the UI thread at start.
    pub themes: Vec<themes::ThemeDef>,
    pub dialog: Dialog,
    pub notice: Option<Notice>,
    pub palette: PaletteState,
    /// The first key of a two-key binding (`g g`, `d d`) waiting for its second.
    pub(crate) pending_key: Option<char>,
    /// The window's content size and whether it has focus, kept by the window hooks.
    pub viewport: (f32, f32),
    pub focused: bool,
    /// A text field had focus at the last key press (the mode pill says INSERT).
    pub typing: bool,
    /// A tray icon is installed (the close button can hide the window).
    pub tray: bool,
    pub jobs: Jobs,
    effects: Effects,
}

impl State {
    /// A state with nothing loaded from or saved to disk: tests, scenes.
    pub fn blank(jobs: Jobs) -> State {
        State {
            store: Store::default(),
            session: None,
            signin: None,
            broker: None,
            connecting: None,
            status: Status::Connecting,
            view: View::MyDay,
            selected: None,
            cursor: None,
            realtime: None,
            last_sync: None,
            sync_due: None,
            retry_secs: 0,
            syncing: false,
            pending: Pending::default(),
            outbox: Outbox::default(),
            outbox_path: None,
            last_drain: None,
            frozen: None,
            open_expanded: true,
            done_expanded: false,
            prefix_filter: None,
            reminders_checked: Timestamp::now(),
            snapshot: None,
            inputs: Inputs::default(),
            ui: UiSettings::default(),
            ui_path: None,
            window_state: None,
            window_dirty: None,
            drawer_open: false,
            lists_focus: false,
            update: None,
            pinned: false,
            kitty_themes: None,
            themes: Vec::new(),
            dialog: Dialog::None,
            notice: None,
            palette: PaletteState::default(),
            pending_key: None,
            viewport: (1100., 760.),
            focused: true,
            typing: false,
            tray: false,
            jobs,
            effects: Effects::default(),
        }
    }

    /// The real app: settings, the offline snapshot and the outbox from disk.
    pub fn load(jobs: Jobs) -> State {
        let mut state = State::blank(jobs);
        state.ui_path = ui_settings::default_path();
        state.ui = state
            .ui_path
            .as_deref()
            .map(ui_settings::load)
            .unwrap_or_default();
        state.snapshot = snapshot::default_path();
        state.store = state
            .snapshot
            .as_deref()
            .and_then(snapshot::load)
            .unwrap_or_default();
        state.outbox_path = outbox::default_path();
        state.outbox = state
            .outbox_path
            .as_deref()
            .map(Outbox::load)
            .unwrap_or_default();
        state.outbox.reapply(&mut state.store);
        // A first run has no snapshot yet, so a saved list is not known: My Day until the next start.
        state.view = state.store.view_for(state.ui.default_list.as_deref());
        state.window_state = None;
        state
    }

    /// Start talking to the service: the sign-in page's token feed, the first sync, the update check.
    pub fn start(&mut self, signin: Result<(SignIn, Broker), String>) {
        match signin {
            Ok((page, broker)) => {
                self.signin = Some(page);
                self.broker = Some(broker);
                self.status = Status::Connecting;
            }
            Err(e) => {
                log::error!("sign-in page: {e}");
                self.status = Status::Error(format!("Sign-in page: {e}"));
            }
        }
        self.select_view(self.view.clone());
        self.load_themes();
        self.connect();
        if self.ui.check_updates {
            self.check_update(false);
        }
    }

    pub fn push(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        self.effects.take()
    }

    /// Tell the user about a failure, in the banner at the top right.
    pub fn toast(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice {
            text: message.into(),
            error: true,
            at: Instant::now(),
        });
    }

    /// The same for news that is not a failure.
    pub fn info(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice {
            text: message.into(),
            error: false,
            at: Instant::now(),
        });
    }

    pub fn outbox_len(&self) -> usize {
        self.outbox.len()
    }

    /// The window was asked to do something from outside: the tray, a second launch.
    pub fn command(&mut self, command: Command) {
        match command {
            Command::Toggle if self.focused => self.push(Effect::Minimize),
            Command::Show | Command::Toggle => self.push(Effect::Show),
            Command::NewTodo => {
                self.push(Effect::Show);
                self.push(Effect::Focus("new-task"));
            }
        }
    }

    pub fn quit(&mut self) {
        self.save_window_state();
        self.push(Effect::Quit);
    }
}
