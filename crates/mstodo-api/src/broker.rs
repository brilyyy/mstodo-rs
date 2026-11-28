//! The token feed from the To Do page (ADR-027): a webview on the user's To Do session hands over
//! each todob2 token it sees; `refresh` asks it to reload the page so MSAL renews the token.
//! The webview itself lives in `mstodo-broker` (macOS: inside the app window, Linux: a GTK thread).

use crate::{Auth, Error, Result};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

pub struct Broker {
    tokens: Receiver<Auth>,
    refresh: Sender<()>,
}

impl Broker {
    /// `tokens` carries every new token of the page; a `()` on `refresh` reloads it.
    pub fn new(tokens: Receiver<Auth>, refresh: Sender<()>) -> Broker {
        Broker { tokens, refresh }
    }

    /// Wait for the next token. The first one can take a while when the user has to sign in.
    pub fn next(&self, timeout: Duration) -> Result<Auth> {
        self.tokens.recv_timeout(timeout).map_err(|e| match e {
            RecvTimeoutError::Timeout => Error::Broker("no token in time".into()),
            RecvTimeoutError::Disconnected => Error::Broker("the sign-in page was closed".into()),
        })
    }

    /// The newest token already received, if any, without waiting.
    pub fn latest(&self) -> Option<Auth> {
        self.tokens.try_iter().last()
    }

    /// Ask for a fresh token (reloads the page; MSAL renews it).
    pub fn refresh(&mut self) -> Result<()> {
        self.refresh
            .send(())
            .map_err(|_| Error::Broker("the sign-in page was closed".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn auth(token: &str) -> Auth {
        Auth {
            token: token.into(),
            anchor: String::new(),
            exp: 0,
        }
    }

    #[test]
    fn latest_takes_the_newest_and_refresh_reaches_the_page() {
        let (tx, rx) = channel();
        let (refresh_tx, refresh_rx) = channel();
        let mut broker = Broker::new(rx, refresh_tx);
        assert!(broker.latest().is_none());
        tx.send(auth("a")).unwrap();
        tx.send(auth("b")).unwrap();
        assert_eq!(broker.latest().unwrap().token, "b");
        broker.refresh().unwrap();
        assert!(refresh_rx.try_recv().is_ok());
    }

    #[test]
    fn a_closed_page_is_an_error_not_a_hang() {
        let (tx, rx) = channel::<Auth>();
        let (refresh_tx, refresh_rx) = channel();
        let mut broker = Broker::new(rx, refresh_tx);
        drop(tx);
        drop(refresh_rx);
        assert!(broker.next(Duration::from_secs(5)).is_err());
        assert!(broker.refresh().is_err());
    }
}
