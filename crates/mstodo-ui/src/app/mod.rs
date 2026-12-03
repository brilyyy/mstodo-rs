//! The window: sidebar (smart lists and lists), task list, detail pane.
//! Blocking API calls run on the background executor; edits show at once and roll back on error.

mod chrome;
mod cursor;
mod detail;
mod edits;
mod lists;
mod mcp;
mod palette;
mod settings;
mod sidebar;
mod sync;
mod task_list;

use crate::instance::Command;
use crate::keys;
use crate::look::{self, Layout};
use crate::signin::SignIn;
use crate::sound::{self, Sound};
use crate::titles;
use crate::tray::TrayEvent;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants};
use gpui_kit::component::calendar::Date as PickerDate;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::date_picker::{DatePicker, DatePickerEvent, DatePickerState};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Selectable, Sizable, ThemeRegistry, TitleBar,
    WindowExt, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::{Date, Weekday};
use jiff::{Timestamp, ZonedDateTime};
use mstodo_api::{Broker, Folder, RealtimeEvent, Task, patch};
use mstodo_core::order;
use mstodo_core::outbox::{self, Op};
use mstodo_core::store::writable;
use mstodo_core::ui_settings::{self, UiSettings};
use mstodo_core::update::{self, Release};
use mstodo_core::window_state::{self, WindowState};
use mstodo_core::{Outbox, Pending, Session, Store, View, highlight, nav, note, snapshot, time};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Task ids in screen order, each with whether it sits in the completed section.
type Shown = Vec<(String, bool)>;

pub struct Channels {
    pub commands: mpsc::Receiver<Command>,
    pub tray: mpsc::Receiver<TrayEvent>,
    /// Requests from `mstodo-mcp` (AI agents).
    pub mcp: mpsc::Receiver<crate::instance::McpRequest>,
}

/// After this long without a token, the status line offers to show the sign-in page.
const SIGN_IN_HINT_AFTER: Duration = Duration::from_secs(20);

enum Status {
    Connecting,
    Syncing,
    Synced(Timestamp),
    Error(String),
}

pub struct TodoApp {
    store: Store,
    session: Option<Arc<Session>>,
    /// The To Do page that hands over tokens; made once, lives as long as the window.
    signin: Option<SignIn>,
    /// Its token feed while no session holds it (before the first connect, after a failed one).
    broker: Option<Broker>,
    /// Waiting for the first token since this moment.
    connecting: Option<Instant>,
    status: Status,
    view: View,
    /// The task whose detail pane is open.
    selected: Option<String>,
    /// The task the keyboard acts on (ring on its row); not the same as `selected`.
    cursor: Option<String>,
    /// Held by the root element, so shortcuts work while no input has focus.
    focus: FocusHandle,
    rows_scroll: ScrollHandle,
    lists_scroll: ScrollHandle,
    /// Sections of the shortcuts dialog.
    help: keys::Help,
    channels: Channels,
    realtime: Option<mpsc::Receiver<RealtimeEvent>>,
    last_sync: Option<Timestamp>,
    /// A full reload is wanted at this moment (debounced, and only once no edit is in flight).
    sync_due: Option<Instant>,
    syncing: bool,
    /// Task edits not confirmed yet: one request in flight per task, later ones merged.
    pending: Pending,
    /// Changes made offline, sent in order once the server answers (`outbox.json`).
    outbox: Outbox,
    outbox_path: Option<PathBuf>,
    /// When the outbox was last tried: a failed try waits a while before the next.
    last_drain: Option<Instant>,
    /// Rows keep their screen order and section until this moment after a click
    /// (view, (id, was in the completed section), until).
    frozen: Option<(View, Shown, Instant)>,
    /// Accordion state of the task list, for the session.
    open_expanded: bool,
    done_expanded: bool,
    /// Only tasks whose `prefix:` badge is this (lowercase); cleared by Esc and by changing view.
    prefix_filter: Option<String>,
    reminders_checked: Timestamp,
    snapshot: Option<PathBuf>,
    new_task: Entity<InputState>,
    new_list: Entity<InputState>,
    list_name: Entity<InputState>,
    title: Entity<InputState>,
    new_step: Entity<InputState>,
    note: Entity<TextareaState>,
    due: Entity<DatePickerState>,
    /// Theme, font and unfocused opacity (`ui.toml`).
    ui: UiSettings,
    ui_path: Option<PathBuf>,
    /// Size of the window as last seen, and when it last changed: saved once resizing pauses.
    window_state: Option<WindowState>,
    window_dirty: Option<Instant>,
    /// A failure to tell the user in a notification: set where there is no window, shown by `tick`.
    toast: Option<String>,
    /// The same for news that is not a failure.
    info: Option<String>,
    /// The sidebar drawer of a narrow window is open.
    drawer_open: bool,
    /// `h` moved the keyboard to the lists: j/k change the list until `l` or Esc.
    lists_focus: bool,
    /// A newer release than this build, found by the update check.
    update: Option<Release>,
    /// macOS: the window floats above the others (the pin button; not saved).
    pinned: bool,
    /// Opacity now on screen, and the focus fade easing it.
    opacity: f32,
    fade: Option<gpui_kit::Task<()>>,
    /// How many kitty themes were found; none while they load.
    kitty_themes: Option<usize>,
    /// The settings dialog's pickers; replaced each time it opens.
    settings_subscriptions: Vec<Subscription>,
    _subscriptions: Vec<Subscription>,
}

type Picker = Entity<SelectState<SearchableVec<SharedString>>>;

fn now_local() -> ZonedDateTime {
    ZonedDateTime::now()
}

fn today() -> Date {
    now_local().date()
}

fn value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().trim().to_string()
}

fn important_tip(important: bool) -> &'static str {
    if important {
        "Remove importance"
    } else {
        "Mark as important"
    }
}

/// Dialogs keep a 16 px margin on each side in a narrow window.
/// What a dragged list carries; it is also the little label that follows the pointer.
#[derive(Clone)]
struct ListDrag {
    id: String,
    name: String,
}

impl Render for ListDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_1()
            .rounded_md()
            .text_sm()
            .bg(cx.theme().sidebar_accent)
            .text_color(cx.theme().sidebar_accent_foreground)
            .shadow_md()
            .child(self.name.clone())
    }
}

fn dialog_max_width(window: &Window) -> Pixels {
    window.viewport_size().width - px(32.)
}

/// Reminder choices like the web app's: later today, tomorrow 9:00, next Monday 9:00.
fn reminder_presets() -> Vec<(String, Timestamp)> {
    let now = now_local();
    let tz = now.time_zone().clone();
    let at = |day: Date, hour: i8| {
        day.at(hour, 0, 0, 0)
            .to_zoned_datetime(tz.clone())
            .ok()
            .map(|z| z.timestamp())
    };
    let mut presets = Vec::new();
    let later = now.hour() + 3;
    if later <= 22
        && let Some(ts) = at(now.date(), later)
    {
        presets.push((format!("Later today ({later}:00)"), ts));
    }
    if let Some(ts) = now.date().tomorrow().ok().and_then(|d| at(d, 9)) {
        presets.push(("Tomorrow (9:00)".into(), ts));
    }
    if let Some(ts) = now
        .date()
        .nth_weekday(1, Weekday::Monday)
        .ok()
        .and_then(|d| at(d, 9))
    {
        presets.push(("Next week, Monday (9:00)".into(), ts));
    }
    presets
}

impl TodoApp {
    pub fn new(channels: Channels, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = placeholder.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let new_task = input("add a task", window, cx);
        let new_list = input("new-list", window, cx);
        let list_name = input("List name", window, cx);
        let title = input("Task name", window, cx);
        let new_step = input("add step", window, cx);
        let (signin, broker, status) = match SignIn::new(window) {
            Ok((signin, broker)) => (Some(signin), Some(broker), Status::Connecting),
            Err(e) => {
                log::error!("sign-in page: {e}");
                (None, None, Status::Error(format!("Sign-in page: {e}")))
            }
        };
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("add note")
                .auto_grow(3, 12)
        });
        let due = cx.new(|cx| DatePickerState::new(window, cx));

        let on_enter = |action: fn(&mut Self, String, &mut Window, &mut Context<Self>)| {
            move |this: &mut Self,
                  state: &Entity<InputState>,
                  event: &InputEvent,
                  window: &mut Window,
                  cx: &mut Context<Self>| {
                if let InputEvent::PressEnter { .. } = event {
                    let text = value(state, cx);
                    if !text.is_empty() {
                        action(this, text, window, cx);
                    }
                }
            }
        };
        let subscriptions = vec![
            cx.subscribe_in(&new_task, window, on_enter(Self::add_task)),
            cx.subscribe_in(&new_list, window, on_enter(Self::add_list)),
            cx.subscribe_in(&list_name, window, on_enter(Self::rename_list)),
            cx.subscribe_in(&title, window, on_enter(Self::rename_task)),
            cx.subscribe_in(&title, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Blur) {
                    this.flush_detail(cx);
                }
            }),
            cx.subscribe_in(&new_step, window, on_enter(Self::add_step)),
            cx.subscribe(&due, |this, _, event: &DatePickerEvent, cx| {
                this.on_due(event, cx)
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.apply_look(window, cx)),
            cx.observe_window_activation(window, |this, window, cx| this.fade_look(window, cx)),
            cx.observe_window_bounds(window, |this, window, _| this.on_window_bounds(window)),
            // A theme file changed: the registry reloaded the plain theme over our font and fixes.
            cx.observe_global_in::<ThemeRegistry>(window, |this, window, cx| {
                this.apply_look(window, cx)
            }),
        ];
        let ui_path = ui_settings::default_path();
        let ui = ui_path
            .as_deref()
            .map(ui_settings::load)
            .unwrap_or_default();

        let (bindings, help) = keys::bindings();
        cx.bind_keys(bindings);
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let snapshot = snapshot::default_path();
        let mut store = snapshot
            .as_deref()
            .and_then(snapshot::load)
            .unwrap_or_default();
        let outbox_path = outbox::default_path();
        let outbox = outbox_path.as_deref().map(Outbox::load).unwrap_or_default();
        outbox.reapply(&mut store);
        // A first run has no snapshot yet, so a saved list is not known: My Day until the next start.
        let view = store.view_for(ui.default_list.as_deref());
        let mut app = TodoApp {
            store,
            session: None,
            signin,
            broker,
            connecting: None,
            status,
            view,
            selected: None,
            cursor: None,
            focus,
            rows_scroll: ScrollHandle::new(),
            lists_scroll: ScrollHandle::new(),
            help,
            channels,
            realtime: None,
            last_sync: None,
            sync_due: None,
            syncing: false,
            pending: Pending::default(),
            outbox,
            outbox_path,
            last_drain: None,
            frozen: None,
            open_expanded: true,
            done_expanded: false,
            prefix_filter: None,
            reminders_checked: Timestamp::now(),
            snapshot,
            new_task,
            new_list,
            list_name,
            title,
            new_step,
            note,
            due,
            ui,
            ui_path,
            window_state: None,
            window_dirty: None,
            toast: None,
            info: None,
            drawer_open: false,
            lists_focus: false,
            update: None,
            pinned: false,
            opacity: 1.,
            fade: None,
            settings_subscriptions: Vec::new(),
            kitty_themes: None,
            _subscriptions: subscriptions,
        };
        app.apply_look(window, cx);
        app.load_themes(cx);
        // Fills the list-name box when the start view is a list.
        app.select_view(app.view.clone(), window, cx);
        app.connect(cx);
        if app.ui.check_updates {
            app.check_update(false, cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if this
                    .update_in(cx, |app, window, cx| app.tick(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        app
    }
}

impl Render for TodoApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = today();
        let layout = look::layout(window.viewport_size().width);
        let selected = self
            .selected
            .as_deref()
            .and_then(|id| self.store.task(id))
            .cloned();
        v_flex()
            .size_full()
            .key_context(keys::CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &keys::NewTask, window, cx| {
                this.new_task.update(cx, |i, cx| i.focus(window, cx))
            }))
            .on_action(cx.listener(|this, _: &keys::NewList, window, cx| {
                this.new_list.update(cx, |i, cx| i.focus(window, cx))
            }))
            .on_action(cx.listener(|this, _: &keys::Back, window, cx| {
                // Escape: leave whatever has focus, then close the drawer, the details, the ring.
                let narrow = look::layout(window.viewport_size().width) == Layout::Narrow;
                if this.focus.contains_focused(window, cx) && !this.focus.is_focused(window) {
                    this.focus.focus(window, cx);
                } else if this.lists_focus || (narrow && this.drawer_open) {
                    this.lists_focus = false;
                    this.drawer_open = false;
                } else if this.selected.is_some() {
                    this.close_detail(cx);
                } else if this.prefix_filter.is_some() {
                    this.prefix_filter = None;
                } else {
                    this.cursor = None;
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &keys::Up, window, cx| this.step(false, window, cx)))
            .on_action(cx.listener(|this, _: &keys::Down, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &keys::First, _, cx| this.jump(false, cx)))
            .on_action(cx.listener(|this, _: &keys::Last, _, cx| this.jump(true, cx)))
            .on_action(cx.listener(|this, _: &keys::HalfPageDown, window, cx| {
                this.half_page(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &keys::HalfPageUp, window, cx| {
                this.half_page(false, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &keys::PaneLeft, window, cx| this.pane_left(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &keys::PaneRight, window, cx| this.pane_right(window, cx)),
            )
            .on_action(cx.listener(|this, _: &keys::ToggleDetail, window, cx| {
                if this.lists_focus {
                    this.pane_right(window, cx);
                } else if let Some(id) = this.cursor.clone() {
                    this.toggle_detail(&id, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &keys::Rename, window, cx| this.rename_cursor(window, cx)),
            )
            .on_action(
                cx.listener(|this, p: &keys::Palette, window, cx| {
                    this.show_palette(p.0, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &keys::ToggleDone, _, cx| {
                if let Some(task) = this.cursor_task() {
                    let (id, done) = (task.id.clone(), !task.is_completed());
                    this.set_completed(&id, done, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::ToggleImportant, _, cx| {
                if let Some(task) = this.cursor_task() {
                    let (id, important) = (task.id.clone(), !task.is_important());
                    this.edit_task(&id, patch::important(important), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::FilterPrefix, _, cx| {
                let key = this
                    .cursor_task()
                    .and_then(|t| highlight::prefix(&t.subject))
                    .map(str::to_ascii_lowercase);
                if key.is_some() {
                    this.prefix_filter = key;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &keys::ToggleMyDay, _, cx| {
                if let Some(id) = this.cursor.clone() {
                    this.toggle_my_day(&id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::DeleteTask, window, cx| {
                if let Some(id) = this.cursor.clone() {
                    this.confirm("Delete this task?", window, cx, move |app, cx| {
                        app.delete_task(&id, cx)
                    });
                }
            }))
            .on_action(cx.listener(|this, go: &keys::GoView, window, cx| {
                let view = this.store.nav_views().get(go.0).cloned();
                this.go_to(view, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::PrevList, window, cx| {
                let view = this.store.view_offset(&this.view, -1);
                this.go_to(view, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::NextList, window, cx| {
                let view = this.store.view_offset(&this.view, 1);
                this.go_to(view, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::SyncNow, _, cx| this.sync(cx)))
            .on_action(
                cx.listener(|this, _: &keys::ShowHelp, window, cx| this.show_help(window, cx)),
            )
            .on_action(cx.listener(|this, _: &keys::ShowSettings, window, cx| {
                this.show_settings(window, cx)
            }))
            .on_action(cx.listener(|this, _: &keys::ToggleSidebar, _, cx| {
                this.drawer_open = !this.drawer_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &keys::Quit, _, cx| this.quit(cx)))
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_title_bar(layout, cx))
            .child(
                h_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(layout != Layout::Narrow, |row| {
                        row.child(self.render_sidebar(today, cx))
                    })
                    .map(|row| match (&selected, layout) {
                        (Some(task), Layout::Wide) => row
                            .child(self.render_main(today, layout, cx))
                            .child(self.render_detail(task, today, false, cx)),
                        (Some(task), _) => row.child(self.render_detail(task, today, true, cx)),
                        (None, _) => row.child(self.render_main(today, layout, cx)),
                    })
                    .when(layout == Layout::Narrow && self.drawer_open, |row| {
                        row.child(self.render_drawer(today, cx))
                    }),
            )
            .child(self.render_status_bar(layout, window, cx))
    }
}
