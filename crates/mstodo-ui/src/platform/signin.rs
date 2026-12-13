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

    pub struct SignIn {
        page: ChildWebview,
        open: bool,
    }

    impl SignIn {
        /// A 1x1 webview inside `window`, the main window.
        pub fn attach(window: &impl HasWindowHandle) -> Result<(SignIn, Broker), String> {
            ChildWebview::attach(window)
                .map(|(page, broker)| (SignIn { page, open: false }, broker))
                .map_err(|e| e.to_string())
        }

        /// What the page wants of the sign-in window now.
        pub fn poll_window(&mut self) -> Option<SignInWindow> {
            self.page.poll()
        }

        pub fn poll(&mut self) {}

        pub fn showing(&self) -> bool {
            self.open
        }

        pub fn set_open(&mut self, open: bool) {
            self.open = open;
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
