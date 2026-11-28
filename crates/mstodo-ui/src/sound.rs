//! Short feedback sounds: the freedesktop theme through `canberra-gtk-play`, fire and forget.

use std::process::{Command, Stdio};
use std::sync::Once;

pub enum Sound {
    Created,
    Completed,
}

pub fn play(sound: Sound) {
    static MISSING: Once = Once::new();
    let id = match sound {
        Sound::Created => "message-new-instant",
        Sound::Completed => "complete",
    };
    let spawned = Command::new("canberra-gtk-play")
        .args(["-i", id])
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
        Err(e) => MISSING.call_once(|| log::warn!("sounds off: canberra-gtk-play: {e}")),
    }
}
