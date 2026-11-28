//! Linux: WebKitGTK on a GTK thread of its own (ADR-027). GPUI does not run GTK, so the page gets
//! its own window, hidden while it only hands over tokens (WebKitGTK keeps hidden pages running)
//! and presented while the user signs in.

use crate::page::{Debounce, Mode};
use crate::webview;
use gtk::glib;
use gtk::prelude::*;
use mstodo_api::Broker;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtUnix};

/// The Tauri app identifier the old broker ran under: its WebKitGTK data dir holds the
/// signed-in session, so it must not change (ADR-019).
const IDENTIFIER: &str = "dev.v0idbr.mstodo-rs";

pub struct GtkBroker {
    show: Sender<()>,
}

impl GtkBroker {
    /// Start the GTK thread with the To Do page. When GTK or WebKit fails there, the broker's
    /// token feed closes and the session reports "the sign-in page was closed".
    pub fn start() -> std::io::Result<(GtkBroker, Broker)> {
        let (token_tx, token_rx) = channel();
        let (refresh_tx, refresh_rx) = channel::<()>();
        let (show_tx, show_rx) = channel::<()>();
        std::thread::Builder::new()
            .name("mstodo-broker-gtk".into())
            .spawn(move || {
                if let Err(e) = gtk::init() {
                    log::error!("broker: GTK: {e}");
                    return;
                }
                let (mode_tx, mode_rx) = channel();
                // Lives as long as the webview: both stay on this thread until gtk::main returns.
                let mut context = WebContext::new(data_dir());
                let window = gtk::Window::new(gtk::WindowType::Toplevel);
                window.set_title("mstodo: sign in to Microsoft");
                window.set_default_size(480, 720);
                // Closing only hides: the page must keep running; the app can show it again.
                window.connect_delete_event(|w, _| {
                    w.hide();
                    glib::Propagation::Stop
                });
                let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
                window.add(&vbox);
                let webview = match webview::to_do(
                    WebViewBuilder::new_with_web_context(&mut context),
                    token_tx,
                    mode_tx,
                )
                .build_gtk(&vbox)
                {
                    Ok(webview) => webview,
                    Err(e) => {
                        log::error!("broker: webview: {e}");
                        return;
                    }
                };
                // Realize the widgets but leave the window unmapped, as Tauri's hidden window did.
                vbox.show_all();
                let mut debounce = Debounce::default();
                glib::timeout_add_local(Duration::from_millis(100), move || {
                    if refresh_rx.try_iter().count() > 0 {
                        log::info!("broker: refresh, reloading the page");
                        if let Err(e) = webview.reload() {
                            log::warn!("broker: reload: {e}");
                        }
                    }
                    let now = Instant::now();
                    for mode in mode_rx.try_iter() {
                        debounce.push(mode, now);
                        if mode == Mode::Keepalive {
                            window.hide();
                        }
                    }
                    if debounce.due(now) {
                        log::info!("broker: showing the sign-in window");
                        window.present();
                    }
                    match show_rx.try_recv() {
                        Ok(()) => window.present(),
                        // The app is gone.
                        Err(TryRecvError::Disconnected) => {
                            gtk::main_quit();
                            return glib::ControlFlow::Break;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                    glib::ControlFlow::Continue
                });
                gtk::main();
            })?;
        Ok((
            GtkBroker { show: show_tx },
            Broker::new(token_rx, refresh_tx),
        ))
    }

    /// Show the page although no sign-in was detected (the escape hatch of the status line).
    pub fn reveal(&self) {
        let _ = self.show.send(());
    }
}

fn data_dir() -> Option<PathBuf> {
    data_dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

/// Tauri's `app_local_data_dir` on Linux: `$XDG_DATA_HOME` (absolute only) or `~/.local/share`,
/// then the identifier.
fn data_dir_from(xdg: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let base = xdg
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join(IDENTIFIER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_matches_tauri() {
        let d =
            |x: Option<&str>, h: Option<&str>| data_dir_from(x.map(Into::into), h.map(Into::into));
        assert_eq!(
            d(None, Some("/home/u")),
            Some(PathBuf::from("/home/u/.local/share/dev.v0idbr.mstodo-rs"))
        );
        assert_eq!(
            d(Some("/x"), Some("/home/u")),
            Some(PathBuf::from("/x/dev.v0idbr.mstodo-rs"))
        );
        assert_eq!(
            d(Some("rel"), Some("/home/u")),
            Some(PathBuf::from("/home/u/.local/share/dev.v0idbr.mstodo-rs"))
        );
        assert_eq!(d(None, None), None);
    }
}
