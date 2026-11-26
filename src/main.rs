// Kuro: index.js + src/win.js.
mod config;
mod settings;
mod store;

use config::Config;
use settings::Settings;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const APP_URL: &str = "https://to-do.live.com/tasks/";
const MAIN: &str = "main";

struct AppState {
    #[expect(dead_code, reason = "read by menus (stage 3) and themes (stage 4)")]
    config: Config,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Kuro's `before-quit`: remember the bounds unless fullscreen.
fn save_window_state(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    if window.is_fullscreen().unwrap_or(false) {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let state = app.state::<AppState>();
    let mut settings = state.settings.lock().unwrap_or_else(|e| e.into_inner());
    let last = &mut settings.last_window_state;
    if let Ok(size) = window.inner_size() {
        let size = size.to_logical::<f64>(scale);
        (last.width, last.height) = (Some(size.width), Some(size.height));
    }
    // Wayland does not report window positions; keep what we had.
    if let Ok(pos) = window.outer_position() {
        let pos = pos.to_logical::<f64>(scale);
        (last.x, last.y) = (Some(pos.x), Some(pos.y));
    }
    settings.save(&state.settings_path);
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().config_dir()?.join("mstodo-rs");
    let config = Config::load(&dir.join("config.json"));
    let settings_path = dir.join("settings.json");
    let settings = Settings::load(&settings_path);

    let monitor = match app.primary_monitor()? {
        Some(m) => Some(m),
        None => app.available_monitors()?.into_iter().next(),
    };
    // shortcut: assumes 1920x1080 when no monitor is reported, fine until someone hits it.
    let work_area = monitor.map_or((1920.0, 1080.0), |m| {
        let size = m.work_area().size.to_logical::<f64>(m.scale_factor());
        (size.width, size.height)
    });
    let geometry = settings::geometry(work_area, &settings.last_window_state);
    let launch_minimized = settings.launch_minimized;

    let shown = AtomicBool::new(false);
    let mut builder = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::External(APP_URL.parse()?))
        .title("mstodo-rs")
        .visible(false)
        .always_on_top(settings.always_on_top)
        .min_inner_size(geometry.min_size.0, geometry.min_size.1)
        .inner_size(geometry.size.0, geometry.size.1)
        .on_navigation(|url| {
            eprintln!("nav: {}{}", url.host_str().unwrap_or(""), url.path());
            true
        })
        .on_page_load(move |window, payload| {
            eprintln!(
                "load: {:?} {}",
                payload.event(),
                payload.url().host_str().unwrap_or("")
            );
            // Kuro's dom-ready: show once, unless launching minimized.
            if !shown.swap(true, Ordering::Relaxed) && !launch_minimized {
                let _ = window.show();
            }
        });
    if let Some((x, y)) = geometry.position {
        builder = builder.position(x, y);
    }
    builder.build()?;

    app.manage(AppState {
        config,
        settings: Mutex::new(settings),
        settings_path,
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        // Kuro's second-instance: bring the existing window back.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .setup(setup)
        .on_window_event(|window, event| {
            // Kuro hides instead of closing; quitting comes from the menu/tray (stage 3).
            if let WindowEvent::CloseRequested { api, .. } = event {
                save_window_state(window.app_handle());
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build app")
        .run(|app, event| {
            if let RunEvent::ExitRequested { .. } = event {
                save_window_state(app);
            }
        });
}
