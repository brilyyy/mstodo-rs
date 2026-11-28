//! The To Do page that hands over its todob2 token (ADR-018, ADR-027), without Tauri.
//!
//! - macOS: [`MacWebview`], a WKWebView inside the app window (WebKit freezes hidden pages).
//! - Linux: [`GtkBroker`], WebKitGTK on its own GTK thread in a window shown only for sign-in.
//!
//! Both give a [`mstodo_api::Broker`] that the session reads tokens from.

pub mod page;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod webview;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{MacWebview, SignInWindow};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::GtkBroker;

pub use page::Mode;
