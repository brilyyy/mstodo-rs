# Native client architecture

Decided in ADR-018. Backend: the To Do web app's own API, `docs/todob2-api.md` (Graph is closed by the organization).

## Crates
| Crate | Role | Depends on |
|---|---|---|
| `mstodo-api` | todob2 HTTP client: models, one method per captured endpoint, PATCH body helpers, paging, `/realtime` SSE lines, token broker client. No UI | ureq, serde, uuid, thiserror |
| `mstodo-core` | App state without GPUI: store, smart lists (My Day, Important, Planned), sync, optimistic edits with rollback, offline snapshot, 401 retry | mstodo-api, jiff, anyhow |
| `mstodo-ui` | GPUI app, binary `mstodo`: sidebar, task list, detail pane, settings dialog, reminders, tray, single instance | mstodo-core, gpui-kit, notify-rust, ksni |
| `mstodo-broker` | Binary `mstodo-broker`: the login/token source for the native client (hidden WebKitGTK window, no other UI) | tauri |

## Token flow
```
mstodo (GPUI) ──spawns──▶ mstodo-broker
                            hidden WebKitGTK window on to-do.office.com (MSTODO_TODO_URL overrides), existing login session
                            injected script hooks fetch/XHR to substrate.office.com/todob2
  ◀── stdout JSON lines ──  {"token": "...", "anchor": "...", "exp": <unix>}
  ── stdin "refresh" ────▶  reload the page, MSAL issues a fresh token
```
- The token lives only in memory and in the parent/child pipe, never on disk.
- Session expired: the broker window shows the Microsoft login, then hides again. Shown/hidden on main-frame loads only; MSAL's silent sign-in iframes must not flash it.
- The broker opens to-do.office.com directly: to-do.live.com redirects work accounts only after the page renders, which a hidden window never does. Personal accounts: `MSTODO_TODO_URL=https://to-do.live.com/tasks/`.
- 401 from todob2: send `refresh`, retry once.
- The broker keeps the single-instance plugin: a second broker exits and the native client reports "is another mstodo-broker running?" (both would share one WebKit data dir). The Tauri identifier stays `dev.v0idbr.mstodo-rs` (ADR-019).

## Sync
- Start: show the offline snapshot (`~/.cache/mstodo-rs/snapshot.json`), then fetch every folder (paging: follow `DeltaLink` until `Value` is empty).
- Edits show at once and are saved through `mstodo_core::Pending`: one request in flight per task, edits made meanwhile wait and go out merged, so fast clicks cannot race or flip values. A failed save drops the task's edits and reloads its list.
- `/realtime`: a `Task` `Created`/`Updated` event carrying the task is applied directly, unless that task has edits in flight. Other events ask for a full reload 2 s later (a burst makes one reload), held back while any edit is in flight; every 5 min a reload as a safety net. A reload re-applies edits still in flight, so the old server values do not flash.
- After a click, rows keep their screen order for 1.5 s (`Store::view_stable`), so a completed task does not jump away under the pointer.
- Blocking `ureq` calls run on GPUI's background executor, never on the UI thread. No tokio: the flicker came from ordering, which an async HTTP client would not change, and a second runtime would need bridging to GPUI's executor.
- shortcut: full refetch instead of incremental delta, until the delta shape of deleted items is captured.

## UI
- `app.rs`: state, edits, rendering. `keys.rs`: actions and bindings (one table, also the Ctrl+/ dialog). `look.rs`: layout breakpoints and the theme/font/translucency applied to gpui-component's global `Theme`.
- Task titles: `mstodo_core::highlight` finds the `word:` badge and inline tokens (display only); `titles.rs` draws them with theme colors pushed to 4.5:1, and a badge click filters the view (ADR-023).
- Layout follows the window width every frame (ADR-022): Wide (≥ 1040) sidebar + list + detail pane; Medium (≥ 640) the details replace the list; Narrow the sidebar is a drawer from the title bar.
- `~/.config/mstodo-rs/ui.toml` (`mstodo_core::ui_settings`): `theme` (`system`, `light`, `dark` or a theme name), `font` (family, absent = theme default), `font_size`, `unfocused_opacity` (100 = off, floor 60).
- Themes come from the user's machine, never the repo: kitty's `kitten themes` cache and custom `.conf` files (`mstodo_core::kitty`, converted to gpui-component theme JSON) and `~/.config/mstodo-rs/themes/*.json`, registered at start off the UI thread. Muted and danger text are pushed to 4.5:1 on the active theme's surfaces (`mstodo_core::contrast`).
- Unfocused translucency: `observe_window_activation` re-applies the look; while unfocused the window background is `Transparent` and surface colors carry the chosen alpha.
- The window size and maximized state are restored on start (`window.toml` in the XDG state dir, ADR-024): saved after a resize pauses and on quit, clamped to the display and to the 360x480 minimum. No position (Wayland).

## Libraries
| Need | Crate | Why |
|---|---|---|
| UI | `gpui-kit 0.11` | Umbrella of gpui-component; pins its own GPUI (`gpui-pre =0.3.14`). Input, Checkbox, VirtualList, DatePicker, Popover/Menu, Sidebar, Notification, Theme. Rust ≥ 1.92 |
| HTTP | `ureq 3` | Blocking, no tokio; runs on GPUI's background executor, SSE on its own thread |
| Dates | `jiff 1` | IANA time zones from the system: My Day "today", Planned grouping, UTC reminders |
| Data | `serde`, `serde_json`, `toml` | Models, snapshot, config in `~/.config/mstodo-rs/` |
| Ids | `uuid` (v4) | `X-Todo-Request-Id`, `CreatedWithLocalId` |
| Errors | `thiserror 2` (api), `anyhow` (core, ui) | GPUI uses anyhow |
| Reminders | `notify-rust 4` | Desktop notifications over D-Bus |
| Tray | `ksni 0.3` | StatusNotifierItem, no GTK |
| Single instance, CLI flags (ADR-010) | `std::os::unix::net` | Socket in `$XDG_RUNTIME_DIR` |
| Logs | `log`, `env_logger` | GPUI logs through `log` |

Not used: tokio, SQLite, an HTML crate (notes are shown as plain text).

## Tests
- `mstodo-api`: fixtures sanitized from the test-list captures; PATCH bodies must equal what the web app sent. `cargo run -p mstodo-api --example smoke` runs live against a throwaway list.
- `mstodo-core`: unit tests for smart lists, rollback, snapshot.
- `mstodo-ui`: `CHECKLIST.md` by hand, a few `TestAppContext` view tests.
