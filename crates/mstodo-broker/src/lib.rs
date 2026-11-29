//! The To Do page that hands over its todob2 token (ADR-018, ADR-027), without Tauri.
//!
//! - macOS, Windows: [`ChildWebview`], a webview inside the app window (WKWebView and WebView2
//!   freeze hidden pages).
//! - Linux: [`GtkBroker`], WebKitGTK on its own GTK thread in a window shown only for sign-in.
//!
//! All give a [`mstodo_api::Broker`] that the session reads tokens from.

pub mod page;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod webview;

#[cfg(any(target_os = "macos", windows))]
mod child;
#[cfg(any(target_os = "macos", windows))]
pub use child::{ChildWebview, SignInWindow};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::GtkBroker;

pub use page::Mode;
