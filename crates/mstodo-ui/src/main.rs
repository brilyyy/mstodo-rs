//! mstodo: native Microsoft To Do client (ADR-018, docs/ARCHITECTURE.md).

mod app;
mod assets;
mod instance;
mod keys;
mod look;
mod sound;
mod titles;
mod tray;

use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::*;
use instance::Command;
use mstodo_core::window_state;
use std::path::PathBuf;

/// The token broker ships next to this binary (target/debug, /usr/bin); else look it up in PATH.
fn broker_path() -> PathBuf {
    std::env::current_exe()
        .map(|exe| exe.with_file_name("mstodo-broker"))
        .ok()
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("mstodo-broker"))
}

/// The saved size, kept inside the display and above the layout's minimum; centered by the compositor.
fn window_bounds(cx: &App) -> WindowBounds {
    let saved = window_state::default_path()
        .as_deref()
        .map(window_state::load)
        .unwrap_or_default();
    // Wayland reports no primary display at startup, but it does list the displays.
    let display = cx
        .primary_display()
        .or_else(|| cx.displays().into_iter().next())
        .map(|d| {
            let size = d.bounds().size;
            (f32::from(size.width), f32::from(size.height))
        });
    let (width, height) = saved.fit(display);
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    if saved.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let args: Vec<String> = std::env::args().collect();
    let commands = match instance::claim(Command::from_args(&args)) {
        Ok(Some(rx)) => rx,
        Ok(None) => return,
        Err(e) => {
            eprintln!("mstodo: single-instance socket: {e}");
            std::process::exit(1);
        }
    };
    let (tray_tx, tray_rx) = std::sync::mpsc::channel();
    tray::spawn(tray_tx);

    application().with_assets(assets::AppAssets).run(move |cx| {
        gpui_kit::init(cx);
        Theme::sync_system_appearance(None, cx);
        // GNOME draws no server-side decorations: the app's TitleBar draws them (drag, buttons).
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("mstodo".into()),
                ..TitleBar::title_bar_options()
            }),
            window_bounds: Some(window_bounds(cx)),
            window_min_size: Some(size(
                px(window_state::MIN_SIZE.0),
                px(window_state::MIN_SIZE.1),
            )),
            app_id: Some("mstodo".into()),
            ..TitleBar::window_options()
        };
        let channels = app::Channels {
            commands,
            tray: tray_rx,
            broker: broker_path(),
        };
        open_window(options, cx, move |window, cx| {
            cx.new(|cx| app::TodoApp::new(channels, window, cx))
        })
        .expect("open the window");
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
}
