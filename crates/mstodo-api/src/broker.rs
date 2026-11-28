//! Talks to `mstodo-broker`: a hidden WebKitGTK window on the user's To Do session
//! that prints the page's todob2 token as JSON lines on stdout and reloads on `refresh`.

use crate::{Auth, Error, Result};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

pub struct Broker {
    child: Child,
    stdin: ChildStdin,
    tokens: Receiver<Auth>,
}

impl Broker {
    pub fn spawn(program: &Path) -> Result<Broker> {
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| Error::Broker(format!("start {}: {e}", program.display())))?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let (tx, tokens) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout)
                .lines()
                .map_while(std::io::Result::ok)
            {
                match serde_json::from_str::<Auth>(&line) {
                    Ok(auth) => {
                        if tx.send(auth).is_err() {
                            return;
                        }
                    }
                    Err(_) => eprintln!("broker: ignored line ({} bytes)", line.len()),
                }
            }
        });
        Ok(Broker {
            child,
            stdin,
            tokens,
        })
    }

    /// Wait for the next token. The first one can take a while when the user has to sign in.
    pub fn next(&self, timeout: Duration) -> Result<Auth> {
        self.tokens.recv_timeout(timeout).map_err(|e| match e {
            RecvTimeoutError::Timeout => Error::Broker("no token in time".into()),
            // The broker exits at once when another broker already runs (single instance).
            RecvTimeoutError::Disconnected => {
                Error::Broker("broker exited; is another mstodo-broker running?".into())
            }
        })
    }

    /// The newest token already received, if any, without waiting.
    pub fn latest(&self) -> Option<Auth> {
        self.tokens.try_iter().last()
    }

    /// Ask for a fresh token (reloads the page; MSAL renews it).
    pub fn refresh(&mut self) -> Result<()> {
        writeln!(self.stdin, "refresh").map_err(|e| Error::Broker(format!("refresh: {e}")))
    }
}

impl Drop for Broker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
