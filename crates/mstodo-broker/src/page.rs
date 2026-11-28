//! What both webviews share: the page script, its messages, and when the sign-in page shows.

use mstodo_api::Auth;
use serde::Deserialize;
use std::time::{Duration, Instant};

/// Injected into the To Do page (main frame only); posts tokens with `window.ipc.postMessage`.
pub const PAGE_SCRIPT: &str = include_str!("../ui/broker.js");

/// The To Do web app's hosts: the page script acts and the IPC is accepted only there.
pub const TODO_HOSTS: [&str; 2] = ["to-do.office.com", "to-do.live.com"];

/// Work accounts: to-do.live.com only redirects to to-do.office.com once the page renders.
/// Personal accounts set `MSTODO_TODO_URL=https://to-do.live.com/tasks/`.
pub fn start_url() -> String {
    std::env::var("MSTODO_TODO_URL").unwrap_or_else(|_| "https://to-do.office.com/tasks/".into())
}

/// The host of `url`, lowercase, without user info or port; empty when there is none.
fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    host.split(':').next().unwrap_or("").to_ascii_lowercase()
}

/// Only https pages of the To Do web app.
pub fn is_todo_url(url: &str) -> bool {
    url.starts_with("https://") && TODO_HOSTS.contains(&host(url).as_str())
}

/// A message of the page script.
#[derive(Debug)]
pub enum Message {
    Token(Auth),
    /// What the script sees (hook installed, request counts); never a secret.
    Log(String),
    /// No token a while after the To Do page loaded: it waits for the user (signed-out landing
    /// page with a Sign in button), so it should be shown.
    Idle,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Wire {
    Token {
        token: String,
        #[serde(default)]
        anchor: String,
        #[serde(default)]
        exp: i64,
    },
    Log {
        message: String,
    },
    Idle,
}

/// Parse an IPC body; anything else (bad JSON, unknown kind, empty token) is `None`.
pub fn parse_message(body: &str) -> Option<Message> {
    match serde_json::from_str::<Wire>(body).ok()? {
        Wire::Token { token, .. } if token.is_empty() => None,
        Wire::Token { token, anchor, exp } => Some(Message::Token(Auth { token, anchor, exp })),
        Wire::Log { message } => Some(Message::Log(message)),
        Wire::Idle => Some(Message::Idle),
    }
}

/// Passes each token on once: the page sends the same one with every request.
#[derive(Default)]
pub struct Dedup {
    last: String,
}

impl Dedup {
    pub fn is_new(&mut self, auth: &Auth) -> bool {
        if self.last == auth.token {
            return false;
        }
        self.last.clone_from(&auth.token);
        true
    }
}

/// How the webview is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Out of the way, still running: macOS 1x1 px in the app window, Linux a hidden window.
    Keepalive,
    /// The user has to act on the page: a login page (sign-in, MFA, consent) finished loading.
    SignIn,
    /// The To Do page got no token: the signed-out landing page, or a page still working. Wants
    /// the user like `SignIn`, but says nothing about whether a login page was seen.
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Started,
    Finished,
}

/// The mode a main-frame load asks for, if any. Any page off the To Do hosts is shown once it
/// has finished loading, so federated sign-in (company ADFS, MFA, account.live.com) stays visible;
/// a silent SSO redirect that never finishes on the login host does not flash.
pub fn mode_for(load: Load, url: &str) -> Option<Mode> {
    match (is_todo_url(url), load) {
        (true, _) => Some(Mode::Keepalive),
        (false, Load::Finished) if url.starts_with("about:") => None,
        (false, Load::Finished) => Some(Mode::SignIn),
        (false, Load::Started) => None,
    }
}

/// How long the page must want sign-in before it is shown: a silent SSO round trip through the
/// login host (every start of a signed-in session) finishes there for a moment.
pub const SHOW_AFTER: Duration = Duration::from_secs(3);

/// How long a shown sign-in page must stay on To Do, after a login page, before it counts as
/// signed in: the page needs a moment to turn the login redirect into a token, and closing it
/// in that moment throws the login away.
pub const SETTLE: Duration = Duration::from_secs(5);

/// For a shown sign-in page without a token of its own (two To Do pages in one process share
/// the work, so it may make no request): has it come back to To Do from a login page for good?
#[derive(Default)]
pub struct Settled {
    seen_login: bool,
    back_since: Option<Instant>,
}

impl Settled {
    pub fn push(&mut self, mode: Mode, now: Instant) {
        match mode {
            Mode::SignIn => {
                self.seen_login = true;
                self.back_since = None;
            }
            Mode::Keepalive if self.seen_login => self.back_since = self.back_since.or(Some(now)),
            Mode::Keepalive | Mode::Idle => {}
        }
    }

    pub fn done(&self, now: Instant) -> bool {
        self.back_since
            .is_some_and(|t| now.duration_since(t) >= SETTLE)
    }
}

/// Holds a `SignIn` wish until it has lasted `SHOW_AFTER`; a To Do load or a token drops it.
#[derive(Default)]
pub struct Debounce {
    since: Option<Instant>,
}

impl Debounce {
    pub fn push(&mut self, mode: Mode, now: Instant) {
        match mode {
            Mode::SignIn | Mode::Idle => self.since = self.since.or(Some(now)),
            Mode::Keepalive => self.since = None,
        }
    }

    /// True once, when the wish has lasted long enough.
    pub fn due(&mut self, now: Instant) -> bool {
        let due = self
            .since
            .is_some_and(|t| now.duration_since(t) >= SHOW_AFTER);
        if due {
            self.since = None;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert!(is_todo_url("https://to-do.office.com/tasks/"));
        assert!(is_todo_url("https://TO-DO.live.com:443/tasks/id/x?a=b"));
        assert!(!is_todo_url("http://to-do.office.com/tasks/"));
        assert!(!is_todo_url("https://to-do.office.com.evil.example/"));
        assert!(!is_todo_url("https://evil.example/?to-do.office.com"));
        assert!(!is_todo_url("https://to-do.office.com@evil.example/"));
        assert!(!is_todo_url(
            "https://login.microsoftonline.com/common/oauth2"
        ));
        assert!(!is_todo_url("about:blank"));
    }

    #[test]
    fn messages() {
        let Some(Message::Token(auth)) =
            parse_message(r#"{"kind":"token","token":"t","anchor":"a","exp":5}"#)
        else {
            panic!("token message");
        };
        assert_eq!(
            (auth.token.as_str(), auth.anchor.as_str(), auth.exp),
            ("t", "a", 5)
        );
        assert!(matches!(
            parse_message(r#"{"kind":"log","message":"hi"}"#),
            Some(Message::Log(m)) if m == "hi"
        ));
        assert!(matches!(
            parse_message(r#"{"kind":"idle"}"#),
            Some(Message::Idle)
        ));
        assert!(parse_message(r#"{"kind":"token","token":""}"#).is_none());
        assert!(parse_message(r#"{"kind":"eval","code":"x"}"#).is_none());
        assert!(parse_message("not json").is_none());
    }

    #[test]
    fn dedup() {
        let auth = |t: &str| Auth {
            token: t.into(),
            anchor: String::new(),
            exp: 0,
        };
        let mut d = Dedup::default();
        assert!(d.is_new(&auth("a")));
        assert!(!d.is_new(&auth("a")));
        assert!(d.is_new(&auth("b")));
        assert!(d.is_new(&auth("a")));
    }

    #[test]
    fn debounce() {
        let t0 = Instant::now();
        let mut d = Debounce::default();
        d.push(Mode::SignIn, t0);
        d.push(Mode::SignIn, t0 + Duration::from_secs(2));
        assert!(!d.due(t0 + Duration::from_secs(2)));
        assert!(d.due(t0 + SHOW_AFTER));
        assert!(!d.due(t0 + SHOW_AFTER * 2), "only once");
        // A silent SSO: login host, then back on To Do before the delay.
        d.push(Mode::SignIn, t0);
        d.push(Mode::Keepalive, t0 + Duration::from_secs(1));
        assert!(!d.due(t0 + SHOW_AFTER * 2));
    }

    #[test]
    fn settled() {
        let t0 = Instant::now();
        let after = |s: u64| t0 + Duration::from_secs(s);
        let mut w = Settled::default();
        // The landing page: To Do loads, idle, "Get started" loads To Do again: not signed in.
        w.push(Mode::Keepalive, t0);
        w.push(Mode::Idle, after(10));
        w.push(Mode::Keepalive, after(12));
        assert!(!w.done(after(60)));
        // Login page, then back on To Do: done once it has stayed there.
        w.push(Mode::SignIn, after(70));
        w.push(Mode::Keepalive, after(80));
        assert!(!w.done(after(82)));
        assert!(w.done(after(80) + SETTLE));
        // Sent back to a login page (MFA): starts over.
        w.push(Mode::SignIn, after(83));
        assert!(!w.done(after(200)));
    }

    #[test]
    fn modes() {
        let todo = "https://to-do.office.com/tasks/";
        let login = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
        let adfs = "https://sts.example.co.id/adfs/ls/";
        assert_eq!(mode_for(Load::Started, todo), Some(Mode::Keepalive));
        assert_eq!(mode_for(Load::Finished, todo), Some(Mode::Keepalive));
        assert_eq!(mode_for(Load::Started, login), None);
        assert_eq!(mode_for(Load::Finished, login), Some(Mode::SignIn));
        assert_eq!(mode_for(Load::Finished, adfs), Some(Mode::SignIn));
        assert_eq!(mode_for(Load::Finished, "about:blank"), None);
    }
}
