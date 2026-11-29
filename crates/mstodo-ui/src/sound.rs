//! Short feedback sounds, fire and forget: the freedesktop theme through `canberra-gtk-play`
//! (Linux), the system sounds through `afplay` (macOS); none on Windows.

use std::process::{Command, Stdio};
use std::sync::Once;

pub enum Sound {
    Created,
    Completed,
}

pub fn play(sound: Sound) {
    static MISSING: Once = Once::new();
    #[cfg(target_os = "macos")]
    let (program, args) = match sound {
        Sound::Created => ("afplay", ["/System/Library/Sounds/Pop.aiff"].as_slice()),
        Sound::Completed => ("afplay", ["/System/Library/Sounds/Glass.aiff"].as_slice()),
    };
    // shortcut: no sounds on Windows yet; a missing program is logged once. Use PlaySound or rodio.
    #[cfg(not(target_os = "macos"))]
    let (program, args) = match sound {
        Sound::Created => (
            "canberra-gtk-play",
            ["-i", "message-new-instant"].as_slice(),
        ),
        Sound::Completed => ("canberra-gtk-play", ["-i", "complete"].as_slice()),
    };
    let spawned = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match spawned {
        // Reap the child off the UI thread so it does not linger as a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => MISSING.call_once(|| log::warn!("sounds off: {program}: {e}")),
    }
}
