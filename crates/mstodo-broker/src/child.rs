//! macOS and Windows: webviews in the app process (ADR-027).
//!
//! WebKit (and WebView2) freeze a page whose view is not in a visible window, so the page that hands over
//! tokens is never hidden: it sits as a 1x1 px subview of the app window. When it needs the
//! user (a login page, the signed-out landing page) for `SHOW_AFTER`, the app opens a sign-in
//! window with a second webview; a token, or that page coming back to To Do from a login page,
//! closes it and the 1x1 page loads To Do again on the shared session. Everything runs on the main thread; the webviews' callbacks only push into
//! channels that `poll` drains.

use crate::page::{self, Debounce, Mode, Settled};
use crate::webview;
use mstodo_api::{Auth, Broker};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;
#[cfg(target_os = "macos")]
use wry::WebViewExtMacOS;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::raw_window_handle::HasWindowHandle;
use wry::{BackgroundThrottlingPolicy, Rect, WebView, WebViewBuilder};

/// The To Do web app checks the browser; a bare WKWebView UA lacks Safari's tokens. WebView2's own
/// UA is Edge's, which To Do accepts.
#[cfg(target_os = "macos")]
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15";

/// What the app should do with the sign-in window.
#[derive(Debug, PartialEq, Eq)]
pub enum SignInWindow {
    Open,
    Close,
}

pub struct ChildWebview {
    /// The 1x1 page in the app window.
    webview: WebView,
    /// The page in the sign-in window while it is open, its load modes, and what they say.
    sign_in: Option<(WebView, Receiver<Mode>, Settled)>,
    modes: Receiver<Mode>,
    refresh: Receiver<()>,
    /// Tokens of both pages, passed on to the session's feed by `poll`.
    page_tokens: Receiver<Auth>,
    page_tokens_tx: Sender<Auth>,
    tokens: Sender<Auth>,
    debounce: Debounce,
    revealed: bool,
}

impl ChildWebview {
    /// Attach to `parent` (the app window) and start loading To Do. Main thread only.
    pub fn attach(parent: &impl HasWindowHandle) -> wry::Result<(ChildWebview, Broker)> {
        let (token_tx, token_rx) = channel();
        let (page_tokens_tx, page_tokens) = channel();
        let (refresh_tx, refresh_rx) = channel();
        let (mode_tx, mode_rx) = channel();
        let webview = page_builder(page_tokens_tx.clone(), mode_tx)
            .with_bounds(rect(0.0, 0.0, 1.0, 1.0))
            // macOS 14+: keep timers running while the app window is minimized or covered.
            .with_background_throttling(BackgroundThrottlingPolicy::Disabled)
            .build_as_child(parent)?;
        let mac = ChildWebview {
            webview,
            sign_in: None,
            modes: mode_rx,
            refresh: refresh_rx,
            page_tokens,
            page_tokens_tx,
            tokens: token_tx,
            debounce: Debounce::default(),
            revealed: false,
        };
        Ok((mac, Broker::new(token_rx, refresh_tx)))
    }

    /// Reload on `refresh` requests, pass tokens on, and say when the sign-in window should open
    /// or close. Call it regularly.
    pub fn poll(&mut self) -> Option<SignInWindow> {
        if self.refresh.try_iter().count() > 0 {
            log::info!("broker: refresh, reloading the page");
            if let Err(e) = self.webview.reload() {
                log::warn!("broker: reload: {e}");
            }
        }
        #[cfg(target_os = "macos")]
        self.keep_keyboard_off_page();
        let mut got_token = false;
        for auth in self.page_tokens.try_iter() {
            let _ = self.tokens.send(auth);
            got_token = true;
        }
        let now = Instant::now();
        for mode in self.modes.try_iter() {
            self.debounce.push(mode, now);
        }
        if got_token {
            self.debounce.push(Mode::Keepalive, now);
        }
        if let Some((_, modes, settled)) = &mut self.sign_in {
            // Two To Do pages in one process share the work: the sign-in page may make no todob2
            // request of its own, so settling on To Do after a login page also means signed in.
            for mode in modes.try_iter() {
                settled.push(mode, now);
            }
            if !(got_token || settled.done(now)) {
                return None;
            }
            log::info!("broker: signed in, closing the sign-in window");
            self.sign_in = None;
            // Off a login page it may have been redirected to, back to To Do on the new session.
            if let Err(e) = self.webview.load_url(&page::start_url()) {
                log::warn!("broker: load: {e}");
            }
            return Some(SignInWindow::Close);
        }
        let open = std::mem::take(&mut self.revealed) | self.debounce.due(now);
        open.then_some(SignInWindow::Open)
    }

    /// The To Do page focuses its own inputs and WebKit then makes the 1x1 view the app window's
    /// first responder: shortcuts still reach GPUI (key equivalents), typed text would not.
    // shortcut: macOS only; on Windows a page focusing its own input may take the keyboard from the
    // app window. Check on a Windows machine before adding a fix.
    #[cfg(target_os = "macos")]
    fn keep_keyboard_off_page(&self) {
        let Some(responder) = self.webview.ns_window().firstResponder() else {
            return;
        };
        let page = self.webview.webview();
        if std::ptr::addr_eq(&*responder, &*page) {
            log::info!("broker: the page took the keyboard, giving it back to the app");
            let _ = self.webview.focus_parent();
        }
    }

    /// Open the sign-in window although no sign-in was detected (status line escape hatch).
    pub fn reveal(&mut self) {
        self.revealed = true;
    }

    /// Put the sign-in page into the newly opened sign-in `window` of `width` x `height` points.
    pub fn attach_sign_in(
        &mut self,
        window: &impl HasWindowHandle,
        width: f64,
        height: f64,
    ) -> wry::Result<()> {
        let (mode_tx, modes) = channel();
        let webview = page_builder(self.page_tokens_tx.clone(), mode_tx)
            .with_bounds(rect(0.0, 0.0, width, height))
            .build_as_child(window)?;
        self.sign_in = Some((webview, modes, Settled::default()));
        Ok(())
    }

    /// The user closed the sign-in window.
    pub fn detach_sign_in(&mut self) {
        self.sign_in = None;
    }
}

fn page_builder<'a>(tokens: Sender<Auth>, modes: Sender<Mode>) -> WebViewBuilder<'a> {
    let builder = webview::to_do(WebViewBuilder::new(), tokens, modes);
    #[cfg(target_os = "macos")]
    let builder = builder.with_user_agent(USER_AGENT);
    builder
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(w, h).into(),
    }
}
