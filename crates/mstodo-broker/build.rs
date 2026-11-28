fn main() {
    // Only these app commands exist for the broker webview; capabilities/broker.json grants them.
    let manifest = tauri_build::AppManifest::new().commands(&["broker_token", "broker_log"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("tauri build");
}
