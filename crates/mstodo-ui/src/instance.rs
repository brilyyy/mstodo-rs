//! Single instance over a Unix socket. A second `mstodo [--toggle|--new-todo]` hands its command to
//! the running one and exits; GNOME keybindings call these flags (ADR-010).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Show,
    Toggle,
    NewTodo,
}

impl Command {
    pub fn from_args(args: &[String]) -> Command {
        if args.iter().any(|a| a == "--toggle") {
            Command::Toggle
        } else if args.iter().any(|a| a == "--new-todo") {
            Command::NewTodo
        } else {
            Command::Show
        }
    }

    fn name(self) -> &'static str {
        match self {
            Command::Show => "show",
            Command::Toggle => "toggle",
            Command::NewTodo => "new-todo",
        }
    }

    fn parse(name: &str) -> Option<Command> {
        [Command::Show, Command::Toggle, Command::NewTodo]
            .into_iter()
            .find(|c| c.name() == name)
    }
}

fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir).join("mstodo.sock"),
        // shortcut: /tmp fallback is shared; fine on systemd desktops, which always set XDG_RUNTIME_DIR.
        None => std::env::temp_dir().join(format!("mstodo-{}.sock", std::process::id())),
    }
}

/// `Some(receiver)` when this is the first instance; `None` after forwarding `command` to it.
pub fn claim(command: Command) -> std::io::Result<Option<Receiver<Command>>> {
    let path = socket_path();
    if let Ok(mut stream) = UnixStream::connect(&path) {
        writeln!(stream, "{}", command.name())?;
        return Ok(None);
    }
    // Nobody answers: a stale socket from a crash.
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut line = String::new();
            if BufReader::new(stream).read_line(&mut line).is_ok()
                && let Some(command) = Command::parse(line.trim())
                && tx.send(command).is_err()
            {
                return;
            }
        }
    });
    Ok(Some(rx))
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn flags() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Command::from_args(&args(&["mstodo"])), Command::Show);
        assert_eq!(
            Command::from_args(&args(&["mstodo", "--toggle"])),
            Command::Toggle
        );
        assert_eq!(
            Command::from_args(&args(&["mstodo", "--new-todo"])),
            Command::NewTodo
        );
        for c in [Command::Show, Command::Toggle, Command::NewTodo] {
            assert_eq!(Command::parse(c.name()), Some(c));
        }
    }
}
