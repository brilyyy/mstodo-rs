//! The wry setup both platforms share: the To Do page, its script, IPC and page-load handlers.

use crate::page::{self, Dedup, Load, Message, Mode};
use mstodo_api::Auth;
use std::cell::RefCell;
use std::sync::mpsc::Sender;
use wry::{NewWindowResponse, PageLoadEvent, WebViewBuilder};

/// Load To Do with the page script; tokens go to `tokens`, wanted modes to `modes`.
pub fn to_do<'a>(
    builder: WebViewBuilder<'a>,
    tokens: Sender<Auth>,
    modes: Sender<Mode>,
) -> WebViewBuilder<'a> {
    let url = page::start_url();
    log::info!("broker: loading {url}");
    let dedup = RefCell::new(Dedup::default());
    let load_modes = modes.clone();
    builder
        .with_url(&url)
        .with_initialization_script_for_main_only(page::PAGE_SCRIPT, true)
        .with_ipc_handler(move |request| ipc(&request, &tokens, &modes, &dedup))
        .with_on_page_load_handler(move |event, url| on_load(event, &url, &load_modes))
        .with_new_window_req_handler(|url, _| {
            log::info!("broker: popup refused: {}", host_and_path(&url));
            NewWindowResponse::Deny
        })
}

fn ipc(
    request: &wry::http::Request<String>,
    tokens: &Sender<Auth>,
    modes: &Sender<Mode>,
    dedup: &RefCell<Dedup>,
) {
    let origin = request.uri().to_string();
    if !page::is_todo_url(&origin) {
        log::warn!("broker: IPC from {} ignored", host_and_path(&origin));
        return;
    }
    match page::parse_message(request.body()) {
        Some(Message::Token(auth)) => {
            if dedup.borrow_mut().is_new(&auth) {
                log::info!("broker: new token, exp {}", auth.exp);
                let _ = tokens.send(auth);
            }
            // Signed in: out of the way, whatever showed the page.
            let _ = modes.send(Mode::Keepalive);
        }
        Some(Message::Idle) => {
            log::info!("broker: no token yet, showing the page");
            let _ = modes.send(Mode::SignIn);
        }
        Some(Message::Log(message)) => log::info!("broker page: {message}"),
        None => log::warn!(
            "broker: unknown IPC message ({} bytes)",
            request.body().len()
        ),
    }
}

fn on_load(event: PageLoadEvent, url: &str, loads: &Sender<Mode>) {
    let load = match event {
        PageLoadEvent::Started => Load::Started,
        PageLoadEvent::Finished => Load::Finished,
    };
    log::info!("broker load: {load:?} {}", host_and_path(url));
    if let Some(mode) = page::mode_for(load, url) {
        let _ = loads.send(mode);
    }
}

/// For logs: no query or fragment, they carry OAuth codes and state.
fn host_and_path(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or("")
}
