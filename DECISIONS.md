# Decisions

Port of Kuro (`~/Dev/kuro`, Electron, v9.1.3) to Rust. Kuro stays as reference.

## ADR-001: Tauri v2 as runtime
Status: accepted (2026-11-26)
Context: Kuro is an Electron wrapper around https://to-do.live.com/tasks/; almost every module calls Electron APIs, so there is no logic worth bridging. Tauri v2 covers window, menu, tray, global shortcuts, autostart.
Decision: Rewrite on Tauri v2 (plain `cargo`, no tauri-cli). JS that runs inside the To-Do page (`browser.js`, `nav.js`, `mode.js`) stays JS as an injected init script; Electron IPC becomes Tauri events.
Consequences: No Node, no Electron. The renderer-side JS is rewritten against Tauri's API, not ported to Rust.

## ADR-002: Accept the WebKitGTK engine
Status: accepted (2026-11-26)
Context: On Linux, Tauri renders with WebKitGTK, not Chromium. DOM selectors and the Microsoft login may behave differently.
Decision: Accept it. Checkpoint 1 is a spike: login + sync in WebKitGTK before anything else is ported.
Consequences: If the spike fails, the port stops and is re-evaluated.

## ADR-003: Keep every feature
Status: accepted (2026-11-26)
Decision: Port all of Kuro's features: menus and the 26 menu shortcuts, tray, 3 global shortcuts, themes (custom/dark/black/dracula/sepia CSS), auto-night, auto-launch, update check, zoom, exit confirmation, single instance, last window state, external links in the system browser, downloads, context menu. `electron-debug` becomes devtools in debug builds. Features broken in Kuro by removed Electron APIs (`remote`, `new-window`, `crashed`) are fixed, not copied.

## ADR-004: Own config, no Kuro compatibility
Status: accepted (2026-11-26)
Decision: The app has its own config under its own name: `~/.config/mstodo-rs/` (shortcut keys, custom theme, settings). It does not read `~/.kuro.json` or Kuro's electron-store file.
Consequences: Users of Kuro set it up again. Format may follow Kuro's (`shortcutKeys`, `theme`) for familiarity, but is not bound to it.

## ADR-005: Target Arch Linux only, for now
Status: accepted (2026-11-26)
Decision: Build and test on Arch (CachyOS, Wayland). Packaging (e.g. a PKGBUILD) comes at the last checkpoint. Windows/macOS out of scope.

## ADR-006: Standalone repo
Status: accepted (2026-11-26)
Decision: New repo at `~/Dev/mstodo-rs`. Kuro is not modified.

## ADR-007: Prove it automatically where possible
Status: accepted (2026-11-26)
Context: A GUI cannot be recorded with `rust-anything app record`.
Decision: (1) Pure logic (config merge, time/auto-night span, version compare, theme CSS, shortcut mapping) gets Rust unit tests, with cases taken from Kuro's code. (2) The injected script is tested with WebKitWebDriver (installed) against local HTML fixtures that carry To-Do's selectors. (3) The app logs navigations and events to stderr, so a smoke run can be checked from the terminal. (4) Only what needs a real Microsoft login (sync, sign-out) is checked by hand, listed in `CHECKLIST.md`.

## ADR-008: Checkpoints
Status: accepted (2026-11-26)
Decision: Stop for the user's go-ahead after each stage in `MAP.md`.
