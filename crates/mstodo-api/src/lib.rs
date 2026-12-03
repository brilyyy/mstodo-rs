//! Client for the Microsoft To Do web backend, `substrate.office.com/todob2` (see `docs/todob2-api.md`).
//! Not a public API: it was captured from the official web app and can change without notice.

mod broker;
mod client;
pub mod model;
pub mod patch;

pub use broker::Broker;
pub use client::{BASE, Client};
pub use model::{Body, DateTimeTz, Folder, RealtimeEvent, Step, Task};

use serde::Deserialize;

/// A todob2 bearer token and the mailbox anchor the web app sends with it.
#[derive(Clone, Deserialize)]
pub struct Auth {
    pub token: String,
    pub anchor: String,
    /// Expiry, unix seconds (0 when unknown).
    #[serde(default)]
    pub exp: i64,
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Auth")
            .field("token", &"<hidden>")
            .field("exp", &self.exp)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("todob2 answered HTTP {0}")]
    Status(u16),
    #[error("todob2 request failed: {0}")]
    Http(ureq::Error),
    #[error("bad request: {0}")]
    Request(String),
    #[error("unexpected JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("reading the response: {0}")]
    Io(#[from] std::io::Error),
    #[error("token broker: {0}")]
    Broker(String),
}

impl Error {
    /// The token expired or was refused: get a fresh one from the broker and retry.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, Error::Status(401))
    }
}

impl Error {
    /// The request never got an answer (no network, DNS, timeout): worth trying again later.
    pub fn is_offline(&self) -> bool {
        matches!(self, Error::Http(_))
    }
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::StatusCode(code) => Error::Status(code),
            e => Error::Http(e),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
