//! Tray icon (StatusNotifierItem). GNOME needs the AppIndicator extension to show it.

use crate::instance::Command;
use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use std::sync::mpsc::Sender;

pub enum TrayEvent {
    Command(Command),
    Quit,
}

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
pub fn spawn(events: Sender<TrayEvent>) {
    if let Err(e) = Tray(events).spawn() {
        log::info!("no tray: {e}");
    }
}
