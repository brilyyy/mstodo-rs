//! The window: sidebar (smart lists and lists), task list, detail pane.
//! Blocking API calls run on the background executor; edits show at once and roll back on error.

use crate::instance::Command;
use crate::keys;
use crate::look::{self, Layout};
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
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Selectable, Sizable, ThemeRegistry, TitleBar,
    WindowExt, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::{Date, Weekday};
use jiff::{Timestamp, ZonedDateTime};
use mstodo_api::{Folder, RealtimeEvent, Task, patch};
use mstodo_core::order;
use mstodo_core::ui_settings::{self, UiSettings};
use mstodo_core::window_state::{self, WindowState};
use mstodo_core::{Pending, Session, Store, View, highlight, nav, note, snapshot, time};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Task ids in screen order, each with whether it sits in the completed section.
type Shown = Vec<(String, bool)>;

pub struct Channels {
    pub commands: mpsc::Receiver<Command>,
    pub tray: mpsc::Receiver<TrayEvent>,
    pub broker: PathBuf,
}

enum Status {
    Connecting,
    Syncing,
    Synced(Timestamp),
    Error(String),
}

pub struct TodoApp {
    store: Store,
    session: Option<Arc<Session>>,
    /// A broker is starting; a second one would only be refused by its single instance.
    connecting: bool,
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
    /// (keys, what it does) rows of the shortcuts dialog.
    help: Vec<(&'static str, &'static str)>,
    channels: Channels,
    realtime: Option<mpsc::Receiver<RealtimeEvent>>,
    last_sync: Option<Timestamp>,
    /// A full reload is wanted at this moment (debounced, and only once no edit is in flight).
    sync_due: Option<Instant>,
    syncing: bool,
    /// Task edits not confirmed yet: one request in flight per task, later ones merged.
    pending: Pending,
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
    /// The sidebar drawer of a narrow window is open.
    drawer_open: bool,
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

fn writable(folder: &Folder) -> bool {
    folder.folder_type.is_none()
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
        let new_task = input("Add a task", window, cx);
        let new_list = input("New list", window, cx);
        let list_name = input("List name", window, cx);
        let title = input("Task name", window, cx);
        let new_step = input("Add step", window, cx);
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Add note")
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
            cx.observe_window_activation(window, |this, window, cx| this.apply_look(window, cx)),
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
        let store = snapshot
            .as_deref()
            .and_then(snapshot::load)
            .unwrap_or_default();
        let mut app = TodoApp {
            store,
            session: None,
            connecting: false,
            status: Status::Connecting,
            view: View::MyDay,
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
            drawer_open: false,
            settings_subscriptions: Vec::new(),
            kitty_themes: None,
            _subscriptions: subscriptions,
        };
        app.apply_look(window, cx);
        app.load_themes(cx);
        app.connect(cx);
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

    // ---- connection and sync ----

    fn connect(&mut self, cx: &mut Context<Self>) {
        if self.connecting {
            return;
        }
        self.connecting = true;
        self.status = Status::Connecting;
        cx.notify();
        let path = self.channels.broker.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { Session::connect(&path) })
                .await;
            this.update(cx, |app, cx| {
                app.connecting = false;
                match result {
                    Ok(session) => {
                        let session = Arc::new(session);
                        app.start_realtime(&session);
                        app.session = Some(session);
                        app.sync(cx);
                    }
                    Err(e) => {
                        app.status = Status::Error(format!("Not connected: {e}"));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn start_realtime(&mut self, session: &Arc<Session>) {
        let (tx, rx) = mpsc::channel();
        let session = session.clone();
        std::thread::spawn(move || {
            session.realtime(|event| {
                log::info!("realtime: {} {:?}", event.kind, event.operation);
                let _ = tx.send(event);
            })
        });
        self.realtime = Some(rx);
    }

    /// Reload everything. Quiet once synced: the status line keeps "Synced" meanwhile.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else {
            return self.connect(cx);
        };
        if self.syncing {
            return;
        }
        self.syncing = true;
        self.sync_due = None;
        if !matches!(self.status, Status::Synced(_)) {
            self.status = Status::Syncing;
        }
        self.last_sync = Some(Timestamp::now());
        let previous = self.store.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { session.load_all(&previous) })
                .await;
            this.update(cx, |app, cx| {
                app.syncing = false;
                match result {
                    Ok((mut store, failed)) => {
                        // Edits still on their way would flash back to the server's old values.
                        app.pending.reapply(&mut store);
                        app.store = store;
                        app.status = if failed.is_empty() {
                            Status::Synced(Timestamp::now())
                        } else {
                            // Their tasks are the old ones: say so, not "Synced".
                            let msg = format!("Couldn't refresh {}", failed.join(", "));
                            app.toast = Some(msg.clone());
                            Status::Error(msg)
                        };
                        app.fix_selection();
                        app.save();
                    }
                    Err(e) => app.status = Status::Error(format!("Sync failed: {e}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&self) {
        if let Some(path) = self.snapshot.clone() {
            let store = self.store.clone();
            std::thread::spawn(move || {
                if let Err(e) = snapshot::save(&path, &store) {
                    log::warn!("saving the snapshot: {e}");
                }
            });
        }
    }

    fn fail(&mut self, what: &str, error: mstodo_api::Error) {
        log::warn!("{what}: {error}");
        let msg = format!("{what} failed: {error}");
        self.toast = Some(msg.clone());
        self.status = Status::Error(msg);
    }

    /// Run a blocking call off the UI thread, then `done` on it with the result.
    fn run<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        call: impl FnOnce(&Session) -> mstodo_api::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, mstodo_api::Result<T>, &mut Context<Self>) + 'static,
    ) -> bool {
        let Some(session) = self.session.clone() else {
            self.status = Status::Error("Not connected yet: changes are not saved".into());
            cx.notify();
            return false;
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { call(&session) })
                .await;
            this.update(cx, |app, cx| {
                done(app, result, cx);
                app.save();
                cx.notify();
            })
            .ok();
        })
        .detach();
        true
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Ok(command) = self.channels.commands.try_recv() {
            self.command(command, window, cx);
        }
        while let Ok(event) = self.channels.tray.try_recv() {
            match event {
                TrayEvent::Command(command) => self.command(command, window, cx),
                TrayEvent::Quit => self.quit(cx),
            }
        }
        if let Some(msg) = self.toast.take() {
            window.push_notification(Notification::error(msg), cx);
        }
        if self
            .window_dirty
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(600))
        {
            self.save_window_state();
        }
        let now = Timestamp::now();
        let events: Vec<RealtimeEvent> = self
            .realtime
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            self.on_realtime(event, cx);
        }
        let age = self
            .last_sync
            .map_or(i64::MAX, |t| now.as_second() - t.as_second());
        if self.session.is_some() && age > 5 * 60 && self.sync_due.is_none() {
            self.sync_due = Some(Instant::now());
        }
        if self.sync_due.is_some_and(|due| Instant::now() >= due) && self.pending.is_empty() {
            self.sync(cx);
        }
        if self
            .frozen
            .as_ref()
            .is_some_and(|(_, _, until)| Instant::now() >= *until)
        {
            self.frozen = None;
            cx.notify();
        }
        let due: Vec<String> = self
            .store
            .reminders_between(self.reminders_checked, now)
            .iter()
            .map(|t| t.subject.clone())
            .collect();
        self.reminders_checked = now;
        if !due.is_empty() {
            std::thread::spawn(move || {
                for subject in due {
                    let shown = notify_rust::Notification::new()
                        .appname("mstodo")
                        .summary("Reminder")
                        .body(&subject)
                        .icon("mstodo-rs")
                        .show();
                    if let Err(e) = shown {
                        log::warn!("reminder notification: {e}");
                    }
                }
            });
        }
    }

    /// A task event carrying the task is applied as is (unless our own edits to it are still on
    /// their way); anything else asks for a reload a moment later, so a burst makes one reload.
    fn on_realtime(&mut self, event: RealtimeEvent, cx: &mut Context<Self>) {
        let upsert = matches!(event.operation.as_deref(), Some("Created" | "Updated"));
        let task = event
            .payload
            .filter(|_| event.kind == "Task" && upsert)
            .and_then(|p| serde_json::from_value::<Task>(p).ok());
        match task {
            Some(task) if self.pending.is_busy(&task.id) => {}
            Some(task) => {
                self.store.upsert_task(task);
                cx.notify();
            }
            None if event.kind == "Setting" => {}
            None => {
                log::info!(
                    "realtime {} {:?}: no task to apply, reloading soon",
                    event.kind,
                    event.operation
                );
                self.sync_due = Some(Instant::now() + Duration::from_secs(2));
            }
        }
    }

    /// Hold the rows where they are for a moment, so the next click lands on what was under it.
    fn freeze(&mut self) {
        let shown = match &self.frozen {
            Some((view, ids, _)) if *view == self.view => ids.clone(),
            _ => {
                let (open, done) = self.store.sections(&self.view, today(), &[]);
                let mark = |rows: Vec<&Task>, done| {
                    rows.into_iter()
                        .map(|t| (t.id.clone(), done))
                        .collect::<Vec<_>>()
                };
                [mark(open, false), mark(done, true)].concat()
            }
        };
        let until = Instant::now() + Duration::from_millis(1500);
        self.frozen = Some((self.view.clone(), shown, until));
    }

    fn command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::Toggle if window.is_window_active() => window.minimize_window(),
            Command::Show | Command::Toggle => window.activate_window(),
            Command::NewTodo => {
                window.activate_window();
                self.new_task
                    .update(cx, |input, cx| input.focus(window, cx));
            }
        }
    }

    // ---- selection ----

    fn select_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if let View::Folder(id) = &view
            && let Some(folder) = self.store.folder(id)
        {
            let name = folder.name.clone();
            self.list_name
                .update(cx, |input, cx| input.set_value(name, window, cx));
        }
        self.view = view;
        self.close_detail(cx);
        self.cursor = None;
        self.frozen = None;
        self.prefix_filter = None;
        self.drawer_open = false;
        cx.notify();
    }

    /// Save what was typed in the detail pane and not saved yet: leaving must not drop it.
    fn flush_detail(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(task) = self.store.task(&id) else {
            return;
        };
        let stored_note = task.body.as_ref().map(note::body_text).unwrap_or_default();
        let note_changed = self.note.read(cx).value().trim_end() != stored_note;
        let typed_title = value(&self.title, cx);
        let title_changed = !typed_title.is_empty() && typed_title != task.subject;
        let mut patches = Vec::new();
        if note_changed {
            let text = self.note.read(cx).value().to_string();
            patches.push(patch::note(&text, Timestamp::now()));
        }
        if title_changed {
            patches.push(patch::subject(&typed_title));
        }
        if !patches.is_empty() {
            self.edit_task(&id, patch::merge(patches), cx);
        }
    }

    fn close_detail(&mut self, cx: &mut Context<Self>) {
        self.flush_detail(cx);
        self.selected = None;
    }

    fn select_task(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() != Some(id) {
            self.flush_detail(cx);
        }
        let Some(task) = self.store.task(id) else {
            return;
        };
        let (subject, text, due) = (
            task.subject.clone(),
            task.body.as_ref().map(note::body_text).unwrap_or_default(),
            time::due_date(task),
        );
        self.selected = Some(id.to_string());
        self.title
            .update(cx, |input, cx| input.set_value(subject, window, cx));
        self.note
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.due.update(cx, |picker, cx| {
            picker.set_date(PickerDate::Single(due), window, cx)
        });
        cx.notify();
    }

    /// The detail pane opens only on purpose: the row's detail button opens it, or closes it again.
    fn toggle_detail(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.as_deref() == Some(id) {
            self.close_detail(cx);
            cx.notify();
        } else {
            self.select_task(id, window, cx);
        }
    }

    fn fix_selection(&mut self) {
        if self
            .selected
            .as_deref()
            .is_some_and(|id| self.store.task(id).is_none())
        {
            self.selected = None;
        }
        if self
            .cursor
            .as_deref()
            .is_some_and(|id| self.store.task(id).is_none())
        {
            self.cursor = None;
        }
        if let View::Folder(id) = &self.view
            && self.store.folder(id).is_none()
        {
            self.view = View::MyDay;
        }
    }

    fn default_folder(&self) -> Option<String> {
        self.store
            .folders
            .iter()
            .find(|f| f.is_default_folder)
            .map(|f| f.id.clone())
    }

    // ---- task edits ----

    /// Show the edit at once, then save it; edits to one task go out one request at a time.
    fn edit_task(&mut self, id: &str, patch: Value, cx: &mut Context<Self>) {
        if self.store.task(id).is_none() {
            return;
        }
        if self.session.is_none() {
            self.run(cx, |_| Ok(()), |_, _, _| {});
            return;
        }
        self.freeze();
        self.store.apply_patch(id, &patch);
        cx.notify();
        if let Some(body) = self.pending.push(id, patch) {
            self.send_edit(id.to_string(), body, cx);
        }
    }

    fn send_edit(&mut self, id: String, body: Value, cx: &mut Context<Self>) {
        let Some(folder) = self.store.task(&id).map(|t| t.parent_folder_id.clone()) else {
            self.pending.clear(&id);
            return;
        };
        let completing = body.get("Status").and_then(Value::as_str) == Some("Completed");
        let (call_id, call_folder) = (id.clone(), folder.clone());
        self.run(
            cx,
            move |s| s.call(|c| c.update_task(&call_folder, &call_id, &body)),
            move |app, result, cx| match result {
                Ok(task) => {
                    if completing {
                        sound::play(Sound::Completed);
                    }
                    // Completing a repeating task: the same id moves to the next due date and the
                    // server adds a completed copy, which only a reload brings in.
                    let refetch = completing && task.recurrence_type().is_some();
                    app.store.upsert_task(task);
                    // Edits made meanwhile: show them over the answer and send them merged.
                    if let Some(next) = app.pending.done(&id) {
                        app.store.apply_patch(&id, &next);
                        app.send_edit(id, next, cx);
                    }
                    if refetch {
                        app.refresh_folder(folder, cx);
                    }
                }
                Err(e) => {
                    app.pending.clear(&id);
                    app.fail("Saving the task", e);
                    app.refresh_folder(folder, cx);
                }
            },
        );
    }

    fn refresh_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        let id = folder.clone();
        self.run(
            cx,
            move |s| s.call(|c| c.tasks(&id)),
            move |app, result, _| match result {
                Ok(tasks) => {
                    app.store.set_folder_tasks(&folder, tasks);
                    app.pending.reapply(&mut app.store);
                }
                Err(e) => app.fail("Reloading the list", e),
            },
        );
    }

    fn set_completed(&mut self, id: &str, done: bool, cx: &mut Context<Self>) {
        let body = if done {
            patch::complete(&now_local())
        } else {
            patch::uncomplete()
        };
        self.edit_task(id, body, cx);
    }

    fn add_task(&mut self, subject: String, window: &mut Window, cx: &mut Context<Self>) {
        let folder = match &self.view {
            View::Folder(id) if self.store.folder(id).is_some_and(writable) => Some(id.clone()),
            _ => self.default_folder(),
        };
        let Some(folder) = folder else { return };
        let now = now_local();
        // Adding from a smart list puts the task in it, as the web app does.
        let extra = match self.view {
            View::MyDay => Some(patch::my_day(now.date(), now.timestamp())),
            View::Important => Some(patch::important(true)),
            View::Planned => Some(patch::due(now.date(), now.time_zone())),
            View::Folder(_) => None,
        };
        let started = self.run(
            cx,
            move |s| {
                let task = s.call(|c| c.create_task(&folder, &subject, Timestamp::now()))?;
                match &extra {
                    Some(body) => s.call(|c| c.update_task(&folder, &task.id, body)),
                    None => Ok(task),
                }
            },
            |app, result, _| match result {
                Ok(task) => {
                    app.store.upsert_task(task);
                    sound::play(Sound::Created);
                }
                Err(e) => app.fail("Adding the task", e),
            },
        );
        if started {
            self.new_task
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn rename_task(&mut self, subject: String, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone() {
            self.edit_task(&id, patch::subject(&subject), cx);
        }
    }

    fn save_note(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let text = self.note.read(cx).value().to_string();
        self.edit_task(&id, patch::note(&text, Timestamp::now()), cx);
    }

    fn on_due(&mut self, event: &DatePickerEvent, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let DatePickerEvent::Change(value) = event;
        let PickerDate::Single(day) = value.date() else {
            return;
        };
        // Selecting a task sets the picker too; only real changes go to the server.
        if self.store.task(&id).and_then(time::due_date) == day {
            return;
        }
        let body = match day {
            Some(day) => patch::due(day, now_local().time_zone()),
            None => patch::clear_due(),
        };
        self.edit_task(&id, body, cx);
    }

    fn delete_task(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.cursor.as_deref() == Some(id) {
            let rows = self.visible();
            self.cursor = nav::step(&rows, Some(id), true)
                .filter(|n| *n != id)
                .or_else(|| nav::step(&rows, Some(id), false))
                .filter(|n| *n != id)
                .cloned();
        }
        let Some(old) = self.store.remove_task(id) else {
            return;
        };
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
        }
        cx.notify();
        let id = id.to_string();
        let started = self.run(
            cx,
            move |s| s.call(|c| c.delete_task(&id)),
            move |app, result, _| {
                if let Err(e) = result {
                    app.store.upsert_task(old);
                    app.fail("Deleting the task", e);
                }
            },
        );
        if !started {
            self.sync(cx);
        }
    }

    fn add_step(&mut self, subject: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let task_id = id.clone();
        let started = self.run(
            cx,
            move |s| s.call(|c| c.add_step(&task_id, &subject, Timestamp::now())),
            move |app, result, _| match result {
                Ok(step) => {
                    if let Some(mut task) = app.store.task(&id).cloned() {
                        task.subtasks.push(step);
                        app.store.upsert_task(task);
                    }
                }
                Err(e) => app.fail("Adding the step", e),
            },
        );
        if started {
            self.new_step
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn set_step(&mut self, task_id: &str, step_id: &str, done: bool, cx: &mut Context<Self>) {
        let Some(old) = self.store.task(task_id).cloned() else {
            return;
        };
        let mut task = old.clone();
        task.subtasks
            .iter_mut()
            .filter(|s| s.id == step_id)
            .for_each(|s| s.is_completed = done);
        self.store.upsert_task(task);
        cx.notify();
        let (t, s_id) = (task_id.to_string(), step_id.to_string());
        self.run(
            cx,
            move |s| s.call(|c| c.set_step_completed(&t, &s_id, done)),
            move |app, result, _| {
                if let Err(e) = result {
                    app.store.upsert_task(old);
                    app.fail("Saving the step", e);
                }
            },
        );
    }

    fn toggle_my_day(&mut self, id: &str, cx: &mut Context<Self>) {
        let now = now_local();
        let in_my_day = self
            .store
            .task(id)
            .and_then(|t| t.committed_day.as_deref().and_then(time::day_of))
            == Some(now.date());
        let body = if in_my_day {
            patch::remove_from_my_day()
        } else {
            patch::my_day(now.date(), now.timestamp())
        };
        self.edit_task(id, body, cx);
    }

    // ---- shortcuts ----

    fn sections<'a>(&'a self, today: Date) -> (Vec<&'a Task>, Vec<&'a Task>) {
        let shown = match &self.frozen {
            Some((view, shown, _)) if *view == self.view => shown.as_slice(),
            _ => &[],
        };
        let (open, done) = self.store.sections(&self.view, today, shown);
        let Some(key) = &self.prefix_filter else {
            return (open, done);
        };
        let keep = |rows: Vec<&'a Task>| -> Vec<&'a Task> {
            rows.into_iter()
                .filter(|t| {
                    highlight::prefix(&t.subject).is_some_and(|p| p.eq_ignore_ascii_case(key))
                })
                .collect()
        };
        (keep(open), keep(done))
    }

    /// Task ids on screen in order; rows of a collapsed section are not on screen.
    fn visible(&self) -> Vec<String> {
        let (open, done) = self.sections(today());
        let open = open.into_iter().filter(|_| self.open_expanded);
        let done = done.into_iter().filter(|_| self.done_expanded);
        open.chain(done).map(|t| t.id.clone()).collect()
    }

    /// Position of a task among the scroll area's children (section headers count).
    fn child_index(&self, id: &str) -> Option<usize> {
        let (open, done) = self.sections(today());
        let mut at = 0;
        for (rows, expanded) in [(open, self.open_expanded), (done, self.done_expanded)] {
            if rows.is_empty() {
                continue;
            }
            at += 1;
            if expanded {
                if let Some(i) = rows.iter().position(|t| t.id == id) {
                    return Some(at + i);
                }
                at += rows.len();
            }
        }
        None
    }

    fn move_cursor(&mut self, forward: bool, cx: &mut Context<Self>) {
        let rows = self.visible();
        self.cursor = nav::step(&rows, self.cursor.as_deref(), forward).cloned();
        if let Some(at) = self.cursor.as_deref().and_then(|id| self.child_index(id)) {
            self.rows_scroll.scroll_to_item(at);
        }
        cx.notify();
    }

    fn cursor_task(&self) -> Option<&Task> {
        self.cursor.as_deref().and_then(|id| self.store.task(id))
    }

    fn go_to(&mut self, view: Option<View>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = view.filter(|v| *v != self.view) {
            self.select_view(view, window, cx);
        }
    }

    fn show_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.help.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            let muted = cx.theme().muted_foreground;
            let rows = rows.iter().map(|(keys, what)| {
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .w(px(130.))
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(*keys),
                    )
                    .child(div().text_color(muted).child(*what))
            });
            dialog
                .title("Keyboard shortcuts")
                .width(px(520.))
                .max_w(dialog_max_width(window))
                .child(v_flex().gap_1().children(rows))
        });
    }

    fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.open_dialog(cx, move |dialog, window, cx| {
            let muted = cx.theme().muted_foreground;
            let line = |text: &'static str| div().text_sm().text_color(muted).child(text);
            dialog
                .title("About mstodo")
                .width(px(440.))
                .max_w(dialog_max_width(window))
                .child(
                    v_flex()
                        .gap_3()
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
                                ),
                        )
                        .child(div().child("A native Microsoft To Do client for Linux, written in Rust with GPUI."))
                        .child(line("It uses the same service as the To Do web app. Not affiliated with or endorsed by Microsoft."))
                        .child(line("Themes come from kitty's collection (kovidgoyal/kitty-themes), read from your own kitty install; each theme keeps its own license."))
                        .child(line("License: MIT")),
                )
        });
    }

    // ---- look ----

    fn apply_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        look::apply(&self.ui, window.is_window_active(), window, cx);
    }

    /// User and kitty themes are read off the UI thread; registering them re-applies the look
    /// through the `ThemeRegistry` observer, so a saved theme name takes effect then.
    fn load_themes(&mut self, cx: &mut Context<Self>) {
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
    fn on_window_bounds(&mut self, window: &Window) {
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
    fn save_window_state(&mut self) {
        self.window_dirty = None;
        if let (Some(path), Some(state)) = (window_state::default_path(), self.window_state)
            && let Err(e) = window_state::save(&path, &state)
        {
            log::warn!("saving {}: {e}", path.display());
        }
    }

    /// Quit, after saving what a resize left unwritten.
    fn quit(&mut self, cx: &mut Context<Self>) {
        if self.window_dirty.is_some() {
            self.save_window_state();
        }
        cx.quit();
    }

    fn save_ui(&self) {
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
    fn picker<T: Clone + PartialEq + 'static>(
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

    fn show_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let sizes = ui_settings::FONT_SIZES
            .map(|s| (SharedString::from(format!("{s} px")), s))
            .to_vec();
        let opacities = ui_settings::OPACITIES
            .map(|o| {
                let label = if o == 100 {
                    "Off: stays opaque".to_string()
                } else {
                    format!("{o}%")
                };
                (SharedString::from(label), o)
            })
            .to_vec();

        let pickers = [
            (
                "Theme",
                self.picker(themes, &ui.theme, true, |s, v| s.theme = v, window, cx),
            ),
            (
                "Font",
                self.picker(fonts, &ui.font, true, |s, v| s.font = v, window, cx),
            ),
            (
                "Text size",
                self.picker(
                    sizes,
                    &ui.font_size,
                    false,
                    |s, v| s.font_size = v,
                    window,
                    cx,
                ),
            ),
            (
                "Opacity while another window has focus",
                self.picker(
                    opacities,
                    &ui.unfocused_opacity,
                    false,
                    |s, v| s.unfocused_opacity = v,
                    window,
                    cx,
                ),
            ),
        ];
        let themes_dir = ui_settings::themes_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let theme_note = match self.kitty_themes {
            None => "Loading kitty themes…".to_string(),
            Some(0) => "No kitty themes found. Run `kitten themes` once in kitty, then \
                        reopen this dialog."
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
            dialog
                .title("Settings")
                .width(px(440.))
                .max_w(dialog_max_width(window))
                .child(v_flex().gap_4().children(fields))
        });
    }

    // ---- list edits ----

    fn add_list(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let started = self.run(
            cx,
            move |s| s.call(|c| c.create_folder(&name, Timestamp::now())),
            |app, result, _| match result {
                Ok(folder) => {
                    app.view = View::Folder(folder.id.clone());
                    app.store.set_folder_tasks(&folder.id, Vec::new());
                    app.store.upsert_folder(folder);
                }
                Err(e) => app.fail("Creating the list", e),
            },
        );
        if started {
            self.new_list
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn rename_list(&mut self, name: String, _: &mut Window, cx: &mut Context<Self>) {
        let View::Folder(id) = self.view.clone() else {
            return;
        };
        self.run(
            cx,
            move |s| s.call(|c| c.rename_folder(&id, &name)),
            |app, result, _| match result {
                Ok(folder) => app.store.upsert_folder(folder),
                Err(e) => app.fail("Renaming the list", e),
            },
        );
    }

    /// Put a custom list at position `to` of the user's lists and save the new order.
    fn move_list_to(&mut self, id: &str, to: usize, cx: &mut Context<Self>) {
        let custom: Vec<(String, Timestamp)> = self
            .store
            .custom_folders()
            .iter()
            .map(|f| {
                let at = f.order_date_time.as_deref().and_then(|t| t.parse().ok());
                (f.id.clone(), at.unwrap_or(Timestamp::UNIX_EPOCH))
            })
            .collect();
        let changes = order::reorder(&custom, id, to);
        if changes.is_empty() {
            return;
        }
        if self.session.is_none() {
            self.run(cx, |_| Ok(()), |_, _, _| {});
            return;
        }
        for (list, at) in &changes {
            self.store.set_folder_order(list, patch::millis(*at));
        }
        cx.notify();
        self.run(
            cx,
            move |s| {
                for (list, at) in &changes {
                    s.call(|c| c.move_folder(list, *at))?;
                }
                Ok(())
            },
            |app, result, cx| {
                if let Err(e) = result {
                    app.fail("Moving the list", e);
                    app.sync(cx);
                }
            },
        );
    }

    fn delete_list(&mut self, id: String, cx: &mut Context<Self>) {
        let call_id = id.clone();
        self.run(
            cx,
            move |s| s.call(|c| c.delete_folder(&call_id)),
            move |app, result, _| match result {
                Ok(()) => {
                    app.store.remove_folder(&id);
                    app.fix_selection();
                }
                Err(e) => app.fail("Deleting the list", e),
            },
        );
    }

    fn confirm(
        &self,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_ok: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let this = cx.entity();
        let on_ok = std::rc::Rc::new(on_ok);
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let (this, on_ok) = (this.clone(), on_ok.clone());
            dialog
                .title(title)
                .description("This can't be undone.")
                .confirm()
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    this.update(cx, |app, cx| on_ok(app, cx));
                    true
                })
        });
    }

    // ---- rendering ----

    fn view_title(&self) -> String {
        match &self.view {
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

    fn status_line(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, error) = match &self.status {
            Status::Connecting => ("Connecting… sign in if a window appears".to_string(), false),
            Status::Syncing => ("Syncing…".to_string(), false),
            Status::Synced(at) => {
                let local = at.to_zoned_datetime(now_local().time_zone().clone());
                (format!("Synced {}", local.strftime("%H:%M")), false)
            }
            Status::Error(e) => (e.clone(), true),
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
    fn nav_row(
        &self,
        label: String,
        icon: Icon,
        view: View,
        today: Date,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let (accent, accent_fg, hover, muted) = (
            theme.sidebar_accent,
            theme.sidebar_accent_foreground,
            theme.list_hover,
            theme.muted_foreground,
        );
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
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .when(active, |d| {
                d.bg(accent)
                    .text_color(accent_fg)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!active, |d| d.hover(move |s| s.bg(hover)))
            .child(icon.small())
            .child(div().flex_1().min_w_0().truncate().child(label))
            .when(count > 0, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(if active { accent_fg } else { muted })
                        .child(count.to_string()),
                )
            })
            .on_click(
                cx.listener(move |this, _, window, cx| this.select_view(view.clone(), window, cx)),
            )
    }

    /// A list of the user's: drag it to sort, right-click for move and delete.
    fn list_row(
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
        self.nav_row(
            name.clone(),
            assets::IconName::List.into(),
            View::Folder(id.clone()),
            today,
            cx,
        )
        .on_drag(
            ListDrag {
                id: id.clone(),
                name,
            },
            |drag, _, _, cx| cx.new(|_| drag.clone()),
        )
        .drag_over::<ListDrag>(move |style, _, _, _| style.bg(drop_hint))
        .on_drop(
            cx.listener(move |this, drag: &ListDrag, _, cx| this.move_list_to(&drag.id, index, cx)),
        )
        .context_menu(move |menu, _, _| {
            let step = |label: &'static str, disabled: bool, to: usize| {
                let (this, id) = (this.clone(), id.clone());
                PopupMenuItem::new(label)
                    .disabled(disabled)
                    .on_click(move |_, _, cx| {
                        this.update(cx, |app, cx| app.move_list_to(&id, to, cx));
                    })
            };
            let (this_d, id_d) = (this.clone(), id.clone());
            menu.item(step("Move up", index == 0, index.saturating_sub(1)))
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

    fn render_sidebar(&self, today: Date, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, fg, border) = {
            let t = cx.theme();
            (t.sidebar, t.sidebar_foreground, t.sidebar_border)
        };
        // Three groups, a rule between them: smart lists, the service's lists, the user's lists.
        let rule = || div().h(px(1.)).mx_2().my_2().bg(border);
        let smart = [
            ("My Day", IconName::Sun, View::MyDay),
            ("Important", IconName::Star, View::Important),
            ("Planned", IconName::Calendar, View::Planned),
        ]
        .map(|(label, icon, view)| {
            self.nav_row(label.into(), icon.into(), view, today, cx)
                .into_any_element()
        });
        let system: Vec<AnyElement> = self
            .store
            .system_folders()
            .into_iter()
            .map(|f| {
                let icon: Icon = match f.folder_type.as_deref() {
                    _ if f.is_default_folder => IconName::Inbox.into(),
                    Some(Folder::FLAGGED_EMAIL) => IconName::Bell.into(),
                    _ if f.id == Folder::PLANNER => IconName::CircleCheck.into(),
                    _ => assets::IconName::List.into(),
                };
                self.nav_row(f.name.clone(), icon, View::Folder(f.id.clone()), today, cx)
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
                    .children(smart)
                    .child(rule())
                    .children(system)
                    .when(!custom.is_empty(), |d| d.child(rule()).children(custom))
                    .vertical_scrollbar(&self.lists_scroll),
            )
            .child(
                v_flex()
                    .p_2()
                    .gap_2()
                    .border_t_1()
                    .border_color(border)
                    .child(Input::new(&self.new_list).small().prefix(IconName::Plus))
                    .child(self.status_line(cx)),
            )
    }

    fn render_task(
        &self,
        task: &Task,
        today: Date,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, hover, active, list) = (
            theme.muted_foreground,
            theme.list_hover,
            theme.list_active,
            theme.secondary,
        );
        let mut meta: Vec<(String, bool)> = Vec::new();
        if task.committed_day.as_deref().and_then(time::day_of) == Some(today)
            && self.view != View::MyDay
        {
            meta.push(("My Day".to_string(), false));
        }
        if !task.subtasks.is_empty() {
            let done = task.subtasks.iter().filter(|s| s.is_completed).count();
            meta.push((format!("{done} of {}", task.subtasks.len()), false));
        }
        if let Some(day) = time::due_date(task) {
            let overdue = day < today && !task.is_completed();
            meta.push((
                format!(
                    "{}Due {}",
                    if overdue { "Overdue · " } else { "" },
                    time::day_label(day, today)
                ),
                overdue,
            ));
        }
        if task.recurrence_type().is_some() {
            meta.push(("Repeats".into(), false));
        }
        if task
            .body
            .as_ref()
            .is_some_and(|b| !note::body_text(b).is_empty())
        {
            meta.push(("Note".into(), false));
        }
        if self.view != View::Folder(task.parent_folder_id.clone())
            && let Some(folder) = self.store.folder(&task.parent_folder_id)
        {
            meta.push((folder.name.clone(), false));
        }
        let (id2, id3, id4, id5) = (
            task.id.clone(),
            task.id.clone(),
            task.id.clone(),
            task.id.clone(),
        );
        let ring = if self.cursor.as_deref() == Some(&task.id) {
            cx.theme().ring
        } else {
            transparent_black()
        };
        let important = task.is_important();
        let selected = self.selected.as_deref() == Some(&task.id);
        let overdue_color = titles::legible(theme, theme.danger, 0.);
        h_flex()
            .id(SharedString::from(format!("task-{}", task.id)))
            .w_full()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_md()
            .border_2()
            .border_color(ring)
            .bg(if selected { active } else { list })
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = Some(id5.clone());
                cx.notify();
            }))
            .child(
                Checkbox::new(SharedString::from(format!("done-{}", task.id)))
                    .checked(task.is_completed())
                    .accessibility_label(format!("Done: {}", task.subject))
                    .on_click(cx.listener(move |this, done: &bool, _, cx| {
                        this.set_completed(&id2, *done, cx)
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(titles::title(
                        &task.id,
                        &task.subject,
                        task.is_completed(),
                        theme,
                        {
                            let app = cx.entity();
                            move |key, _, cx| {
                                app.update(cx, |this, cx| {
                                    this.prefix_filter = Some(key);
                                    cx.notify();
                                })
                            }
                        },
                    ))
                    .when(!meta.is_empty(), |d| {
                        // Overdue gets its own color (4.5:1 on every row state), the rest stays quiet.
                        d.child(h_flex().flex_wrap().text_xs().text_color(muted).children(
                            meta.into_iter().enumerate().map(|(i, (text, alert))| {
                                let text = if i == 0 { text } else { format!(" · {text}") };
                                div()
                                    .when(alert, |d| d.text_color(overdue_color))
                                    .child(text)
                            }),
                        ))
                    }),
            )
            .child(
                Button::new(SharedString::from(format!("star-{}", task.id)))
                    .icon(if important {
                        IconName::StarFill
                    } else {
                        IconName::Star
                    })
                    .ghost()
                    .small()
                    .tooltip(important_tip(important))
                    .accessibility_label(format!("{}: {}", important_tip(important), task.subject))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_task(&id3, patch::important(!important), cx)
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("detail-{}", task.id)))
                    .icon(IconName::ChevronRight)
                    .ghost()
                    .small()
                    .selected(selected)
                    .tooltip(if selected { "Close details" } else { "Details" })
                    .accessibility_label(format!("Details: {}", task.subject))
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.toggle_detail(&id4, window, cx)
                        }),
                    ),
            )
    }

    /// A collapsible section of the task list: header with count, then the rows when expanded.
    /// Flat, so the scroll area's children are headers and rows (`child_index`).
    fn render_section(
        &self,
        label: &'static str,
        rows: Vec<impl IntoElement>,
        expanded: bool,
        toggle: fn(&mut Self) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let header = Button::new(label)
            .icon(if expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .label(format!("{label} {}", rows.len()))
            .ghost()
            .small()
            .on_click(cx.listener(move |this, _, _, cx| {
                let flag = toggle(this);
                *flag = !*flag;
                cx.notify();
            }));
        let rows = rows.into_iter().filter(|_| expanded);
        std::iter::once(header.into_any_element())
            .chain(rows.map(IntoElement::into_any_element))
            .collect()
    }

    /// What the list area says when it has no rows: still loading, failed, or really empty.
    fn render_empty(&self, can_add: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let loaded = !self.store.folders.is_empty();
        let (title, detail, retry) = match &self.status {
            Status::Connecting | Status::Syncing if !loaded => {
                ("Loading your lists…".to_string(), String::new(), false)
            }
            Status::Error(e) if !loaded => ("Couldn't load your tasks".into(), e.clone(), true),
            _ => (
                match &self.prefix_filter {
                    Some(key) => format!("No “{key}:” tasks in {}", self.view_title()),
                    None => format!("No tasks in {}", self.view_title()),
                },
                if can_add {
                    "Type in “Add a task” above, or press Ctrl+N.".into()
                } else {
                    String::new()
                },
                false,
            ),
        };
        v_flex()
            .py_8()
            .px_4()
            .gap_2()
            .items_center()
            .text_center()
            .child(div().font_weight(FontWeight::MEDIUM).child(title))
            .when(!detail.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail),
                )
            })
            .when(retry, |d| {
                d.child(
                    Button::new("retry")
                        .icon(IconName::RefreshCw)
                        .label("Try again")
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| this.sync(cx))),
                )
            })
    }

    fn render_main(&self, today: Date, layout: Layout, cx: &mut Context<Self>) -> impl IntoElement {
        let folder = match &self.view {
            View::Folder(id) => self.store.folder(id).cloned(),
            _ => None,
        };
        let editable_list = folder
            .as_ref()
            .is_some_and(|f| writable(f) && !f.is_default_folder);
        let can_add = folder.as_ref().is_none_or(writable);
        let subtitle = match self.view {
            View::MyDay => today.strftime("%A, %B %-d").to_string(),
            _ => String::new(),
        };
        let header = h_flex()
            .gap_2()
            .child(if editable_list {
                div()
                    .flex_1()
                    .child(Input::new(&self.list_name).appearance(false))
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.view_title()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(subtitle),
                    )
                    .into_any_element()
            })
            .when_some(folder.filter(|_| editable_list), |row, folder| {
                row.child(
                    Button::new("delete-list")
                        .icon(IconName::Delete)
                        .ghost()
                        .small()
                        .tooltip("Delete list")
                        .accessibility_label("Delete list")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let id = folder.id.clone();
                            this.confirm("Delete this list?", window, cx, move |app, cx| {
                                app.delete_list(id.clone(), cx)
                            });
                        })),
                )
            });
        let (open, done) = self.sections(today);
        let open: Vec<_> = open
            .into_iter()
            .map(|t| self.render_task(t, today, cx))
            .collect();
        let done: Vec<_> = done
            .into_iter()
            .map(|t| self.render_task(t, today, cx))
            .collect();
        let (open_expanded, done_expanded) = (self.open_expanded, self.done_expanded);
        let empty = open.is_empty() && done.is_empty();
        let narrow = layout == Layout::Narrow;
        v_flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .map(|d| if narrow { d.p_3() } else { d.p_4() })
            .gap_3()
            .child(header)
            .when_some(self.prefix_filter.clone(), |d, key| {
                d.child(
                    h_flex().child(
                        Button::new("clear-filter")
                            .icon(IconName::Close)
                            .label(format!("{key}:"))
                            .small()
                            .tooltip("Show all tasks (Esc)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefix_filter = None;
                                cx.notify();
                            })),
                    ),
                )
            })
            .when(can_add, |d| {
                d.child(Input::new(&self.new_task).prefix(IconName::Plus))
            })
            .child(
                v_flex()
                    .id("rows")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .gap_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.rows_scroll)
                    .when(!open.is_empty(), |d| {
                        d.children(self.render_section(
                            "Tasks",
                            open,
                            open_expanded,
                            |app| &mut app.open_expanded,
                            cx,
                        ))
                    })
                    .when(!done.is_empty(), |d| {
                        d.children(self.render_section(
                            "Completed",
                            done,
                            done_expanded,
                            |app| &mut app.done_expanded,
                            cx,
                        ))
                    })
                    .when(empty, |d| d.child(self.render_empty(can_add, cx)))
                    .vertical_scrollbar(&self.rows_scroll),
            )
            // The sidebar, which holds the status line, is a closed drawer here.
            .when(narrow, |d| d.child(self.status_line(cx)))
    }

    /// `full`: the details take the main column (with a back button) instead of a side pane.
    fn render_detail(
        &self,
        task: &Task,
        today: Date,
        full: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let this = cx.entity();
        let id = task.id.clone();
        let muted = cx.theme().muted_foreground;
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
                            .label("Back")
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
                        div()
                            .flex_1()
                            .child(Input::new(&self.title).appearance(false)),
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
                    .gap_1()
                    .pl_1()
                    .children(steps)
                    .child(Input::new(&self.new_step).small().prefix(IconName::Plus)),
            )
            .child(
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
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_my_day(&id_day, cx))),
            )
            .child(remind)
            .child(
                DatePicker::new(&self.due)
                    .placeholder("Add due date")
                    .cleanable(true)
                    .small(),
            )
            .child(repeat_button)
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
    }
}

impl TodoApp {
    fn render_title_bar(&self, layout: Layout, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.drawer_open;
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
                        ),
                ),
        )
    }

    /// The sidebar over the content of a narrow window; a click beside it closes it.
    fn render_drawer(&self, today: Date, cx: &mut Context<Self>) -> impl IntoElement {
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
                    })),
            )
            .child(
                // Shadow: the drawer is the one surface above the content.
                h_flex()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .shadow_lg()
                    .child(self.render_sidebar(today, cx)),
            )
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
                } else if narrow && this.drawer_open {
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
            .on_action(cx.listener(|this, _: &keys::Up, _, cx| this.move_cursor(false, cx)))
            .on_action(cx.listener(|this, _: &keys::Down, _, cx| this.move_cursor(true, cx)))
            .on_action(cx.listener(|this, _: &keys::ToggleDetail, window, cx| {
                if let Some(id) = this.cursor.clone() {
                    this.toggle_detail(&id, window, cx);
                }
            }))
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
    }
}
