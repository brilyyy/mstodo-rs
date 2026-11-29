//! Single instance over a Unix socket (a loopback TCP port on Windows). A second `mstodo [--toggle|--new-todo]` hands its command to
//! the running one and exits; GNOME keybindings call these flags (ADR-010).

use std::io::{BufRead, BufReader, Write};
#[cfg(windows)]
use std::net::{TcpListener as Listener, TcpStream as Stream};
#[cfg(unix)]
use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};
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

#[cfg(unix)]
fn socket_path() -> std::path::PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => std::path::PathBuf::from(dir).join("mstodo.sock"),
        // shortcut: /tmp fallback is shared; fine on systemd desktops, which always set XDG_RUNTIME_DIR.
        None => std::env::temp_dir().join(format!("mstodo-{}.sock", std::process::id())),
    }
}

// shortcut: a fixed loopback port that any local user can reach; they can only show or toggle the
// window. Upgrade to a named pipe with an owner-only ACL if that matters.
#[cfg(windows)]
const ADDR: (&str, u16) = ("127.0.0.1", 47836);

fn connect() -> std::io::Result<Stream> {
    #[cfg(unix)]
    return Stream::connect(socket_path());
    #[cfg(windows)]
    return Stream::connect(ADDR);
}

fn bind() -> std::io::Result<Listener> {
    #[cfg(unix)]
    {
        // Nobody answered: a stale socket from a crash.
        let path = socket_path();
        let _ = std::fs::remove_file(&path);
        Listener::bind(path)
    }
    #[cfg(windows)]
    Listener::bind(ADDR)
}

/// `Some(receiver)` when this is the first instance; `None` after forwarding `command` to it.
pub fn claim(command: Command) -> std::io::Result<Option<Receiver<Command>>> {
    if let Ok(mut stream) = connect() {
        writeln!(stream, "{}", command.name())?;
        return Ok(None);
    }
    let listener = bind()?;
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
