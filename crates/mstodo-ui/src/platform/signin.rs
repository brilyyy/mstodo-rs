//! The To Do sign-in page that feeds the session its tokens (ADR-027), one per platform.
//! Linux: a GTK window of its own on its own thread, shown only to sign in. macOS, Windows: a 1x1
//! webview in the app window plus a sign-in window when needed (`attach`, from the window hook).

use mstodo_api::Broker;

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use mstodo_broker::GtkBroker;

    pub struct SignIn(GtkBroker);

    impl SignIn {
        pub fn start() -> Result<(SignIn, Broker), String> {
            GtkBroker::start()
                .map(|(gtk, broker)| (SignIn(gtk), broker))
                .map_err(|e| e.to_string())
        }

        /// The GTK thread shows and hides its own window.
        pub fn poll(&mut self) {}

        pub fn showing(&self) -> bool {
            false
        }

        pub fn reveal(&mut self) {
            self.0.reveal();
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
mod imp {
    use super::*;
    use mstodo_broker::{ChildWebview, SignInWindow};
    use rune::raw_window_handle::HasWindowHandle;
    use rune::{AppSpec, WindowHandle, WindowSpec, open_window};

    const SIZE: (f32, f32) = (480., 640.);

    pub struct SignIn {
        page: ChildWebview,
        window: Option<WindowHandle>,
        attached: bool,
    }

    impl SignIn {
        /// A 1x1 webview inside `window`, the main window.
        pub fn attach(window: &impl HasWindowHandle) -> Result<(SignIn, Broker), String> {
            let (page, broker) = ChildWebview::attach(window).map_err(|e| e.to_string())?;
            let signin = Self {
                page,
                window: None,
                attached: false,
            };
            Ok((signin, broker))
        }

        pub fn poll(&mut self) {
            if let Some(window) = &self.window {
                if window.is_closed() {
                    self.page.detach_sign_in();
                    self.window = None;
                    self.attached = false;
                } else if !self.attached && window.is_ready() {
                    window.set_size_limits(Some(SIZE), Some(SIZE));
                    let result = window
                        .with_raw_handle(|parent| {
                            self.page
                                .attach_sign_in(&parent, SIZE.0.into(), SIZE.1.into())
                                .map_err(|e| e.to_string())
                        })
                        .and_then(|result| result);
                    match result {
                        Ok(()) => self.attached = true,
                        Err(e) => {
                            log::error!("Opening sign-in page: {e}");
                            window.close();
                        }
                    }
                }
            }
            match self.page.poll() {
                Some(SignInWindow::Open) if self.window.is_none() => {
                    let spec =
                        AppSpec::new("Sign in to Microsoft To Do", SIZE, || (), |_, _| rune::el());
                    self.window = Some(open_window(WindowSpec::new("sign-in", spec)));
                }
                Some(SignInWindow::Close) => {
                    if let Some(window) = self.window.take() {
                        window.close();
                    }
                    self.attached = false;
                }
                _ => {}
            }
        }

        pub fn showing(&self) -> bool {
            self.window.is_some()
        }

        pub fn reveal(&mut self) {
            self.page.reveal();
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    use super::*;

    pub struct SignIn;

    impl SignIn {
        pub fn start() -> Result<(SignIn, Broker), String> {
            Err("no sign-in page on this platform".into())
        }
        pub fn poll(&mut self) {}
        pub fn showing(&self) -> bool {
            false
        }
        pub fn reveal(&mut self) {}
    }
}

pub use imp::SignIn;
