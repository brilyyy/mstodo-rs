//! Single instance over a Unix socket (a loopback TCP port on Windows). A second `mstodo [--toggle|--new-todo]` hands its command to
//! the running one and exits; GNOME keybindings call these flags (ADR-010).

use std::io::{BufRead, BufReader, Write};
#[cfg(windows)]
use std::net::{TcpListener as Listener, TcpStream as Stream};
#[cfg(unix)]
use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};
use std::sync::mpsc::{Receiver, Sender, channel};

/// One JSON-RPC line from `mstodo-mcp`, and where its answer goes (`None` for a notification).
pub type McpRequest = (String, Sender<Option<String>>);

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

// shortcut: a fixed loopback port that any local user can reach; they can only show or toggle the
// window (MCP is refused here). Upgrade to a named pipe with an owner-only ACL if that matters.
#[cfg(windows)]
const ADDR: (&str, u16) = ("127.0.0.1", 47836);

fn connect() -> std::io::Result<Stream> {
    #[cfg(unix)]
    return Stream::connect(mstodo_core::paths::instance_socket());
    #[cfg(windows)]
    return Stream::connect(ADDR);
}

fn bind() -> std::io::Result<Listener> {
    #[cfg(unix)]
    {
        // Nobody answered: a stale socket from a crash.
        let path = mstodo_core::paths::instance_socket();
        let _ = std::fs::remove_file(&path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let listener = Listener::bind(&path)?;
        // The socket hands out task data over MCP: owner only, also in the shared /tmp fallback.
        let owner_only = std::os::unix::fs::PermissionsExt::from_mode(0o600);
        std::fs::set_permissions(&path, owner_only)?;
        Ok(listener)
    }
    #[cfg(windows)]
    Listener::bind(ADDR)
}

/// `Some((commands, mcp requests))` when this is the first instance; `None` after forwarding
/// `command` to it. A connection whose first line is `mcp` stays open for `mstodo-mcp`.
pub fn claim(
    command: Command,
) -> std::io::Result<Option<(Receiver<Command>, Receiver<McpRequest>)>> {
    if let Ok(mut stream) = connect() {
        writeln!(stream, "{}", command.name())?;
        return Ok(None);
    }
    let listener = bind()?;
    let (tx, rx) = channel();
    let (mcp_tx, mcp_rx) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            if line.trim() == "mcp" {
                #[cfg(unix)]
                {
                    let mcp = mcp_tx.clone();
                    std::thread::spawn(move || serve_mcp(reader, mcp));
                }
                continue;
            }
            if let Some(command) = Command::parse(line.trim())
                && tx.send(command).is_err()
            {
                return;
            }
        }
    });
    Ok(Some((rx, mcp_rx)))
}

/// Pass each line of an `mstodo-mcp` connection to the app and write back its answer, one at a time.
#[cfg_attr(windows, allow(dead_code))]
fn serve_mcp(reader: BufReader<Stream>, requests: Sender<McpRequest>) {
    let Ok(mut out) = reader.get_ref().try_clone() else {
        return;
    };
    for line in reader.lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let (tx, rx) = channel();
        if requests.send((line, tx)).is_err() {
            return;
        }
        match rx.recv() {
            Ok(Some(reply)) if writeln!(out, "{reply}").is_err() => return,
            Ok(_) => {}
            // The app dropped the request (it is closing).
            Err(_) => return,
        }
    }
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
