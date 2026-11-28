# Port map

Goal: Kuro (Electron) rewritten as a Tauri v2 app for Arch Linux, now a workspace (ADR-017). Stages 1-N0 below are history: the wrapper was removed and the crate is now `crates/mstodo-broker` (ADR-019). Decisions: `DECISIONS.md`.
Reference source: `~/Dev/kuro` (commit 9803507).

## Stages (checkpoint after each, ADR-008)

| # | Stage | Kuro source | State |
|---|-------|-------------|-------|
| 1 | Spike: login + sync in WebKitGTK | `index.js` (window, loadURL) | done 2026-11-26: login, sync, session persist confirmed by user |
| 2 | Window + config + settings: size/min size, last window state, hide on close, single instance, Accept-Language, launch minimized, always on top | `index.js`, `win.js`, `config.js`, `configs/linux.js`, `settings.js`, `file.js`, `util.js` | done 2026-11-26: 7 unit tests, smoke run; see CHECKLIST.md |
| 3 | Menus + shortcuts + tray + global shortcuts + dialogs (menu bar later replaced, ADR-014) | `menu/*`, `keymap.js`, `tray.js`, `dialog.js` | done 2026-11-26 pending checklist: 12 unit tests, smoke run (CLI flags, bad shortcut warning). Update menu items wait for stage 5 |
| 4a | Injected script: page commands, list navigation, shortcuts, FAB, settings window (ADR-014) | `browser.js`, `nav.js` | done 2026-11-26 pending checklist: 13 unit tests; IPC from the To-Do page proven with a temporary probe |
| 4b | Themes and modes: CSS, custom mode, auto night, invert new task, external links | `browser.js`, `mode.js`, `time.js`, `style/*.css` | open |
| 5 | Auto-launch, update check, downloads, context menu, PKGBUILD | `startup.js`, `update.js`, `url.js`, electron-dl, electron-context-menu | PKGBUILD + icon done 2026-11-26 (ADR-016); update check, downloads, context menu open |

## Differences from Kuro
- Accept-Language header is not set by hand: WebKitGTK sends the system locale already.
- `lastURL` is not stored: Kuro wrote it but never read it.
- Invalid `config.json`: kept as is, defaults used (Kuro crashed). Unparsable `settings.json`: moved to `.bak`.
- Window position is not restored on Wayland (compositor decides).

## Out of scope
Windows, snap/flatpak/nix packaging, a macOS .app bundle (macOS runs from `cargo`, ADR-027), Kuro config compatibility (ADR-004, ADR-005).

## Open questions
- None. (Tray needs the AppIndicator GNOME extension; the user installs it.)

## Native client (ADR-018, `docs/ARCHITECTURE.md`)

| # | Stage | State |
|---|-------|-------|
| N1 | `mstodo-api` + `mstodo-broker` + live smoke example | done 2026-11-27: 7 api tests, `just smoke` passed live (all calls, guessed undo bodies, realtime sends Task events) |
| N2 | `mstodo-core`: store, sync, smart lists, realtime trigger, 401 retry, offline snapshot | done 2026-11-27: 10 tests |
| N3 | `mstodo-ui` shell: sidebar, task list, add, complete, important | done 2026-11-27 pending checklist: 30 s live run synced 4 lists / 86 tasks into the snapshot; client-side title bar |
| N4 | Detail pane (steps, My Day, due, reminder, repeat, note, rename, delete), list CRUD | done 2026-11-27 pending checklist; undo bodies (reopen, remove My Day, clear due, never repeat) guessed, checked by `just smoke` |
| N5 | Reminder notifications, tray, single instance, PKGBUILD for `mstodo` | done 2026-11-27 pending checklist: tray needs a StatusNotifier host (none on this GNOME) |
| later | Attachments, move task, categories, groups, sharing, incremental delta (need captures) | open |
