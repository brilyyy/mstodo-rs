//! mstodo: native Microsoft To Do client (ADR-018, docs/ARCHITECTURE.md), drawn with Rune.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod platform;
mod ui;

use app::{Jobs, State};
use platform::instance::{self, Command};
use rune::{App, AppSpec, Tx};

const APP_ID: &str = "mstodo";

/// Hand what other threads bring (second launches, MCP lines) to the window's thread.
fn forward(
    handle: rune::AppHandle<State>,
    commands: std::sync::mpsc::Receiver<Command>,
    mcp: std::sync::mpsc::Receiver<instance::McpRequest>,
) {
    let for_commands = handle.clone();
    std::thread::spawn(move || {
        while let Ok(command) = commands.recv() {
            for_commands.update(move |state: &mut State, tx: &mut Tx| {
                state.command(command);
                ui::fx::drain(state, tx);
            });
        }
    });
    std::thread::spawn(move || {
        while let Ok((line, reply)) = mcp.recv() {
            handle.update(move |state: &mut State, tx: &mut Tx| {
                state.on_mcp(line, reply);
                ui::fx::drain(state, tx);
            });
        }
    });
}

/// Call `State::tick` twice a second.
fn ticker(handle: rune::AppHandle<State>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(app::TICK);
            handle.update(|state: &mut State, tx: &mut Tx| {
                state.tick();
                ui::fx::drain(state, tx);
            });
        }
    });
}

/// The size of the last session, kept within sensible bounds.
fn start_size() -> (f32, f32) {
    let saved = mstodo_core::window_state::default_path()
        .map(|p| mstodo_core::window_state::load(&p))
        .unwrap_or_default();
    saved.fit(None)
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let headless = rune::is_headless();
    let channels = if headless {
        None
    } else {
        let args: Vec<String> = std::env::args().collect();
        match instance::claim(Command::from_args(&args)) {
            Ok(Some(rx)) => Some(rx),
            Ok(None) => return,
            Err(e) => {
                eprintln!("mstodo: single-instance socket: {e}");
                std::process::exit(1);
            }
        }
    };
    rune::set_app_id(APP_ID);

    let spec = AppSpec::<State> {
        min_size: Some(mstodo_core::window_state::MIN_SIZE),
        scenes: app::scenes::SCENES,
        ..AppSpec::without_init("mstodo", start_size(), ui::view)
    };
    let app = App::new_with(spec, || State::blank(Jobs::manual()));
    if let Some((commands, mcp)) = channels {
        forward(app.handle(), commands, mcp);
        ticker(app.handle());
    }
    let handle = app.handle();
    let init_handle = handle.clone();
    let ready_handle = handle.clone();
    let tray = std::sync::Arc::new(std::sync::Mutex::new(None));
    let tray_slot = tray.clone();
    app.init(move || {
        if headless {
            return app::scenes::demo(Jobs::manual());
        }
        let state = State::load(Jobs::Live(init_handle));
        // Child webviews on macOS and Windows need the native handle from on_ready.
        #[cfg(any(target_os = "macos", windows))]
        return state;
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let mut state = state;
            state.start(platform::signin::SignIn::start());
            state
        }
    })
    .on_key_capture(ui::hooks::on_key)
    .keep_running()
    .on_focus(ui::hooks::on_focus)
    .on_window_geometry(ui::hooks::on_geometry)
    .on_close_request(ui::hooks::on_close_request)
    .on_ready(move |_window| {
        if !headless {
            #[cfg(any(target_os = "macos", windows))]
            {
                let window = _window.clone();
                ready_handle.update(move |state, _| {
                    let signin = window
                        .with_raw_handle(|parent| platform::signin::SignIn::attach(&parent))
                        .and_then(|result| result);
                    state.start(signin);
                });
            }
            let installed = platform::tray::install(ready_handle.clone());
            let has_tray = installed.is_some();
            *tray_slot.lock().expect("tray slot") = installed;
            ready_handle.update(move |s: &mut State, _| s.tray = has_tray);
        }
    })
    .run();
    drop(tray);
}
