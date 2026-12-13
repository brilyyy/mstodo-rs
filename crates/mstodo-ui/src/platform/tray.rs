//! The tray icon: Show, New to-do, Quit; a click toggles the window.

use crate::app::State;
use crate::platform::instance::Command;
use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};

/// The app icon (512 px), also the Linux tray's fallback when the theme lacks `mstodo-rs`.
pub const APP_ICON: &[u8] = include_bytes!("../../assets/mstodo.png");

const TRAY_SIZE: u32 = 64;

/// The app icon shrunk to the tray's size by averaging blocks of pixels (8-bit RGBA only).
fn icon() -> Option<TrayIcon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(APP_ICON))
        .read_info()
        .ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    let (width, height) = (frame.width, frame.height);
    let (bx, by) = (width / TRAY_SIZE, height / TRAY_SIZE);
    if bx == 0 || by == 0 {
        return Some(TrayIcon::rgba(width, height, rgba));
    }
    let mut out = Vec::with_capacity((TRAY_SIZE * TRAY_SIZE * 4) as usize);
    for y in 0..TRAY_SIZE {
        for x in 0..TRAY_SIZE {
            let mut sum = [0u32; 4];
            for dy in 0..by {
                for dx in 0..bx {
                    let at = (((y * by + dy) * width + x * bx + dx) * 4) as usize;
                    (0..4).for_each(|c| sum[c] += u32::from(rgba[at + c]));
                }
            }
            out.extend(sum.map(|s| (s / (bx * by)) as u8));
        }
    }
    Some(TrayIcon::rgba(TRAY_SIZE, TRAY_SIZE, out))
}

fn menu() -> Vec<TrayItem> {
    vec![
        TrayItem::action("show", "Show"),
        TrayItem::action("new-todo", "New to-do"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit"),
    ]
}

fn send(handle: &AppHandle<State>, command: Command) {
    handle.update(move |state: &mut State, tx: &mut Tx| {
        state.command(command);
        crate::ui::fx::drain(state, tx);
    });
}

/// Add the icon. Call it once the window exists (`App::on_ready`); `None` when there is no tray host.
pub fn install(handle: AppHandle<State>) -> Option<Tray> {
    let mut spec = TraySpec::new("mstodo", "mstodo", icon()?)
        .tooltip("mstodo")
        .menu(menu());
    spec = spec.icon_name("mstodo-rs");
    let events = handle.clone();
    let tray = Tray::new(spec, move |event: TrayEvent| match event {
        TrayEvent::Activate { .. } => send(&events, Command::Toggle),
        TrayEvent::Menu(id) => match id.as_str() {
            "show" => send(&events, Command::Show),
            "new-todo" => send(&events, Command::NewTodo),
            "quit" => events.quit(),
            _ => {}
        },
        _ => {}
    });
    tray.inspect_err(|e| log::info!("no tray: {e}")).ok()
}
