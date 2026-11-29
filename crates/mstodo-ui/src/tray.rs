//! Tray icon: StatusNotifierItem on Linux (GNOME needs the AppIndicator extension to show it),
//! the notification area on Windows.

use crate::instance::Command;
use std::sync::mpsc::Sender;

#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))] // no tray on macOS
pub enum TrayEvent {
    Command(Command),
    Quit,
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use ksni::blocking::TrayMethods;
    use ksni::menu::StandardItem;

    struct Tray(Sender<TrayEvent>);

    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "mstodo".into()
        }

        fn title(&self) -> String {
            "mstodo".into()
        }

        // Installed by the PKGBUILD into the hicolor theme.
        fn icon_name(&self) -> String {
            "mstodo-rs".into()
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            let _ = self.0.send(TrayEvent::Command(Command::Toggle));
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            let item = |label: &str, event: fn() -> TrayEvent| {
                StandardItem {
                    label: label.into(),
                    activate: Box::new(move |tray: &mut Self| {
                        let _ = tray.0.send(event());
                    }),
                    ..Default::default()
                }
                .into()
            };
            vec![
                item("Show", || TrayEvent::Command(Command::Show)),
                item("New to-do", || TrayEvent::Command(Command::NewTodo)),
                ksni::MenuItem::Separator,
                item("Quit", || TrayEvent::Quit),
            ]
        }
    }

    /// Start the tray on its own thread. Fails quietly when no tray host is running.
    pub fn spawn(events: Sender<TrayEvent>) -> bool {
        let started = Tray(events).spawn();
        if let Err(e) = &started {
            log::info!("no tray: {e}");
        }
        started.is_ok()
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    fn icon() -> Option<Icon> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(crate::assets::APP_ICON))
            .read_info()
            .ok()?;
        let mut rgba = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut rgba).ok()?;
        // The app icon is 8-bit RGBA.
        Icon::from_rgba(rgba, frame.width, frame.height).ok()
    }

    /// Add the icon to the notification area. Call it on the main thread: the window that gets the
    /// tray's messages belongs to the thread that creates it, and GPUI's message loop runs there.
    /// The events arrive through that loop, so no thread is needed.
    pub fn spawn(events: Sender<TrayEvent>) -> bool {
        let (show, new_todo, quit) = (
            MenuItem::new("Show", true, None),
            MenuItem::new("New to-do", true, None),
            MenuItem::new("Quit", true, None),
        );
        let menu = Menu::new();
        let appended =
            menu.append_items(&[&show, &new_todo, &PredefinedMenuItem::separator(), &quit]);
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("mstodo");
        if let Some(icon) = icon() {
            builder = builder.with_icon(icon);
        }
        let tray = match appended
            .map_err(|e| e.to_string())
            .and_then(|()| builder.build().map_err(|e| e.to_string()))
        {
            Ok(tray) => tray,
            Err(e) => {
                log::info!("no tray: {e}");
                return false;
            }
        };
        // The icon leaves the notification area when it is dropped: it lives as long as the app.
        std::mem::forget(tray);

        let (show, new_todo, quit) = (show.id().clone(), new_todo.id().clone(), quit.id().clone());
        let menu_events = events.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let sent = if event.id == show {
                TrayEvent::Command(Command::Show)
            } else if event.id == new_todo {
                TrayEvent::Command(Command::NewTodo)
            } else if event.id == quit {
                TrayEvent::Quit
            } else {
                return;
            };
            let _ = menu_events.send(sent);
        }));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = events.send(TrayEvent::Command(Command::Toggle));
            }
        }));
        true
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod imp {
    use super::*;

    pub fn spawn(_: Sender<TrayEvent>) -> bool {
        false
    }
}

/// Start the tray; false when there is none (no tray host running, or no tray on this platform).
pub use imp::spawn;
