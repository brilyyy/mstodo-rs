//! The To Do sign-in page that feeds the session its tokens (ADR-027), one per platform.
//! macOS, Windows: a 1x1 webview in this window plus a sign-in window when needed. Linux: a GTK
//! window of its own, shown only to sign in.

use gpui_kit::Window;
use mstodo_api::Broker;

#[cfg(any(target_os = "macos", windows))]
mod imp {
    use super::*;
    use gpui_kit::{
        AnyWindowHandle, App, AppContext as _, Bounds, IntoElement, Render, TitlebarOptions,
        WindowBounds, WindowOptions, div, px, size,
    };
    use mstodo_broker::{ChildWebview, SignInWindow};

    const SIZE: (f32, f32) = (480., 720.);

    pub struct SignIn {
        mac: ChildWebview,
        window: Option<AnyWindowHandle>,
    }

    /// The sign-in window's own GPUI content: none, the webview covers it.
    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            div()
        }
    }

    impl SignIn {
        pub fn new(window: &Window) -> Result<(SignIn, Broker), String> {
            ChildWebview::attach(window)
                .map(|(mac, broker)| (SignIn { mac, window: None }, broker))
                .map_err(|e| e.to_string())
        }

        /// Open the sign-in window when the page needs the user, close it once signed in.
        pub fn poll(&mut self, cx: &mut App) {
            if let Some(handle) = self.window
                && !cx.windows().contains(&handle)
            {
                self.window = None;
                self.mac.detach_sign_in();
            }
            match self.mac.poll() {
                Some(SignInWindow::Open) if self.window.is_none() => self.open(cx),
                Some(SignInWindow::Close) => {
                    if let Some(handle) = self.window.take() {
                        let _ = handle.update(cx, |_, window, _| window.remove_window());
                    }
                }
                _ => {}
            }
        }

        fn open(&mut self, cx: &mut App) {
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Sign in to Microsoft To Do".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(SIZE.0), px(SIZE.1)),
                    cx,
                ))),
                // The webview has a fixed size: it does not follow a resize.
                is_resizable: false,
                ..Default::default()
            };
            let mac = &mut self.mac;
            let opened = cx.open_window(options, |window, cx| {
                if let Err(e) = mac.attach_sign_in(window, SIZE.0.into(), SIZE.1.into()) {
                    log::error!("sign-in window: {e}");
                }
                cx.new(|_| Blank)
            });
            match opened {
                Ok(handle) => self.window = Some(handle.into()),
                Err(e) => log::error!("sign-in window: {e}"),
            }
        }

        /// The sign-in window is open.
        pub fn showing(&self) -> bool {
            self.window.is_some()
        }

        pub fn reveal(&mut self) {
            self.mac.reveal();
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use mstodo_broker::GtkBroker;

    pub struct SignIn(GtkBroker);

    impl SignIn {
        pub fn new(_: &Window) -> Result<(SignIn, Broker), String> {
            GtkBroker::start()
                .map(|(gtk, broker)| (SignIn(gtk), broker))
                .map_err(|e| e.to_string())
        }

        /// The GTK thread shows and hides its own window.
        pub fn poll(&mut self, _: &mut gpui_kit::App) {}

        pub fn showing(&self) -> bool {
            false
        }

        pub fn reveal(&mut self) {
            self.0.reveal();
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    use super::*;

    pub struct SignIn;

    impl SignIn {
        pub fn new(_: &Window) -> Result<(SignIn, Broker), String> {
            Err("no sign-in page on this platform".into())
        }
        pub fn poll(&mut self, _: &mut gpui_kit::App) {}
        pub fn showing(&self) -> bool {
            false
        }
        pub fn reveal(&mut self) {}
    }
}

pub use imp::SignIn;
