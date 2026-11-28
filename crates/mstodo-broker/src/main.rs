//! The token broker (ADR-018, ADR-019): the native client spawns this binary; it never runs by hand.
mod broker;

fn main() {
    // Two brokers must never share the WebKitGTK data dir, so a second start exits.
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {
            eprintln!("broker: another start ignored, one broker already runs");
        }))
        .setup(|app| {
            // Work accounts: to-do.live.com only redirects to to-do.office.com once the page
            // renders, which a hidden window never does. Personal accounts set the live.com URL.
            let url = std::env::var("MSTODO_TODO_URL")
                .unwrap_or_else(|_| "https://to-do.office.com/tasks/".into());
            broker::setup(app, url.parse()?)
        })
        .invoke_handler(tauri::generate_handler![
            broker::broker_token,
            broker::broker_log
        ])
        .build(tauri::generate_context!())
        .expect("failed to build app")
        .run(|_, _| {});
}
