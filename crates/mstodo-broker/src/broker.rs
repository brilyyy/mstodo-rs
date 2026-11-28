//! A hidden window on the To Do page (ADR-018), keeping the WebKitGTK session of the app identifier. Prints `{"token","anchor","exp"}` lines on stdout for the native client;
//! reads `refresh` (reload the page, MSAL renews the token) from stdin, exits on stdin EOF.

use std::io::{BufRead, Write};
use std::sync::Mutex;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

pub const BROKER: &str = "broker";
const LOGIN_HOSTS: [&str; 2] = ["login.microsoftonline.com", "login.live.com"];

/// The page script reports each new token it sees on a todob2 request.
#[tauri::command]
pub fn broker_token(token: String, anchor: String, exp: i64) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last == token {
        return;
    }
    let line = serde_json::json!({ "token": token, "anchor": anchor, "exp": exp });
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        // The native client is gone.
        std::process::exit(0);
    }
    *last = token;
}

/// What the page script sees (hook installed, todob2 requests with or without a token); no secrets.
#[tauri::command]
pub fn broker_log(message: String) {
    eprintln!("broker page: {message}");
}

pub fn setup(app: &tauri::App, url: tauri::Url) -> Result<(), Box<dyn std::error::Error>> {
    WebviewWindowBuilder::new(app, BROKER, WebviewUrl::External(url))
        .title("mstodo sign-in")
        .initialization_script(include_str!("../ui/broker.js"))
        .visible(false)
        .inner_size(480.0, 720.0)
        // Main-frame loads only: on_navigation also fires for MSAL's silent sign-in iframes,
        // which would flash the window although no sign-in is needed.
        .on_page_load(|window, payload| {
            let url = payload.url();
            let login = url.host_str().is_some_and(|h| LOGIN_HOSTS.contains(&h));
            eprintln!(
                "broker load: {:?} {}{} login={login}",
                payload.event(),
                url.host_str().unwrap_or(""),
                url.path()
            );
            // Show the window only while Microsoft asks the user to sign in.
            let _ = if login { window.show() } else { window.hide() };
        })
        .build()?;

    let handle = app.handle().clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line.trim() == "refresh"
                && let Some(window) = handle.get_webview_window(BROKER)
            {
                let _ = window.eval("location.reload()");
            }
        }
        handle.exit(0);
    });
    Ok(())
}
