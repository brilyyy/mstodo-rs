//! `mstodo-mcp`: MCP server over stdio for AI agents (`claude mcp add mstodo -- mstodo-mcp`).
//! It only carries lines to the running mstodo app, starting it when needed; the app answers,
//! since it holds the only To Do token (docs/ARCHITECTURE.md).

#[cfg(unix)]
fn main() {
    use std::io::{Write, copy};
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    let path = mstodo_core::paths::instance_socket();
    let mut app = match UnixStream::connect(&path) {
        Ok(stream) => stream,
        Err(_) => {
            start_app();
            // The socket is up as soon as the app runs; signing in can come later.
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                std::thread::sleep(Duration::from_millis(250));
                match UnixStream::connect(&path) {
                    Ok(stream) => break stream,
                    Err(e) if Instant::now() >= deadline => {
                        eprintln!("mstodo-mcp: the mstodo app did not start: {e}");
                        std::process::exit(1);
                    }
                    Err(_) => {}
                }
            }
        }
    };
    if let Err(e) = app.write_all(b"mcp\n") {
        eprintln!("mstodo-mcp: talking to the app: {e}");
        std::process::exit(1);
    }
    let mut to_app = app.try_clone().expect("clone the socket");
    std::thread::spawn(move || {
        let _ = copy(&mut std::io::stdin().lock(), &mut to_app);
        // The agent is gone: let the app close its end, which ends the copy below.
        let _ = to_app.shutdown(Shutdown::Write);
    });
    let _ = copy(&mut app, &mut std::io::stdout().lock());
}

/// Start `mstodo` from next to this binary (else from PATH), in its own process group so it
/// outlives the agent that started us.
#[cfg(unix)]
fn start_app() {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("mstodo"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| "mstodo".into());
    let started = Command::new(&exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    if let Err(e) = started {
        eprintln!("mstodo-mcp: starting {}: {e}", exe.display());
    }
}

// shortcut: the Windows app listens on a loopback port any local user can reach, so it refuses
// MCP; upgrade both to a named pipe with an owner-only ACL to support it.
#[cfg(windows)]
fn main() {
    eprintln!("mstodo-mcp: not supported on Windows yet");
    std::process::exit(1);
}
