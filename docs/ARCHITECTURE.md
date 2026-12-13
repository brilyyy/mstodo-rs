# Native client architecture

Decided in ADR-018. Backend: the To Do web app's own API, `docs/todob2-api.md` (Graph is closed by the organization).

## Crates
| Crate | Role | Depends on |
|---|---|---|
| `mstodo-api` | todob2 HTTP client: models, one method per captured endpoint, PATCH body helpers, paging, `/realtime` SSE lines, the `Broker` token feed (channels). No UI | ureq, serde, uuid, thiserror |
| `mstodo-core` | App state without any UI toolkit: store, smart lists (My Day, Important, Planned), sync, optimistic edits with rollback, offline snapshot, 401 retry | mstodo-api, jiff, anyhow |
| `mstodo-ui` | Rune app, binary `mstodo`: sidebar, task list, detail pane, settings dialog, reminders, tray, single instance | mstodo-core, mstodo-broker, rune, notify-rust |
| `mstodo-mcp` | MCP over stdio for AI agents. Library: JSON-RPC lines and the tools over `Store` (used by the app). Binary `mstodo-mcp`: carries the lines to the running app | mstodo-core, mstodo-api |
| `mstodo-broker` | Library: the To Do page that signs in and hands over tokens (ADR-027). macOS: WKWebView inside the app window; Linux: WebKitGTK on its own GTK thread | wry, gtk (Linux) |

## Token flow
```
mstodo (Rune) ── one process ──────────────────────────────────────────────
  macOS: WKWebView, 1x1 px subview of the app window; a separate sign-in window with a second webview when needed
  Linux: WebKitGTK on thread mstodo-broker-gtk, its own window, hidden unless signing in
    page: to-do.office.com (MSTODO_TODO_URL overrides), script hooks fetch/XHR to todob2
    window.ipc.postMessage {"kind":"token"|"log"|"idle", ...}  ──▶  mpsc ──▶ Broker ──▶ Session
    Broker::refresh  ──▶  reload the page, MSAL issues a fresh token
```
- The token lives only in memory, never on disk. IPC is accepted only from https To Do pages.
- The page is shown when a main-frame load finishes off the To Do hosts (Microsoft login, company ADFS, MFA), or when the page script sees no token 10 s after load (signed-out landing page with "Get started"); on Linux it goes away when the page is back on To Do or a token arrives, on macOS the sign-in window closes on its first token and the 1x1 page reloads To Do. The status line offers "Show sign-in page" after 20 s without a token.
- macOS: WebKit freezes pages whose view is not in a visible window, so the webview is never hidden, only shrunk; background throttling is off (macOS 14+). A minimized window can still delay a renewal.
- Linux keeps the old Tauri WebKit data dir, `~/.local/share/dev.v0idbr.mstodo-rs` (ADR-019), so no new sign-in. `instance::claim` keeps it to one process.
- 401 from todob2: refresh, retry once.

## Sync
- Offline: a change that cannot reach the server (no session yet, or a transport error) goes to `outbox.json` (`~/.local/state/mstodo-rs/`), is shown at once, and is replayed in order after the next connect or on `tick`. Things made offline carry `local-…` ids, swapped for the server's after their create. Local wins; a change the server refuses is dropped with a notice.
- Start: show the offline snapshot (`~/.cache/mstodo-rs/snapshot.json`), then fetch every folder (paging: follow `DeltaLink` until `Value` is empty).
- Edits show at once and are saved through `mstodo_core::Pending`: one request in flight per task, edits made meanwhile wait and go out merged, so fast clicks cannot race or flip values. A failed save drops the task's edits and reloads its list.
- `/realtime`: a `Task` `Created`/`Updated` event carrying the task is applied directly, unless that task has edits in flight. Other events ask for a full reload 2 s later (a burst makes one reload), held back while any edit is in flight; every 5 min a reload as a safety net. A reload re-applies edits still in flight, so the old server values do not flash.
- After a click, rows keep their screen order for 1.5 s (`Store::view_stable`), so a completed task does not jump away under the pointer.
- Blocking `ureq` calls run on worker threads (`app::Jobs`), never on the UI thread. No tokio: the flicker came from ordering, which an async HTTP client would not change, and a second runtime would need bridging to GPUI's executor.
- shortcut: full refetch instead of incremental delta, until the delta shape of deleted items is captured.

## MCP
```
agent ──stdio──▶ mstodo-mcp ──instance socket, first line "mcp"──▶ mstodo (thread per connection)
                 (starts mstodo when the socket is not there)        │ line + reply channel
                                                                     ▼
                                    TodoApp::tick ─▶ mstodo_mcp::handle(&Store, now, line)
```
- The app answers because it holds the only token. `mstodo-mcp` has no session of its own; it only copies lines.
- JSON-RPC 2.0, one message per line, written by hand with `serde_json` (`rmcp` would bring tokio). Methods: `initialize`, `ping`, `tools/list`, `tools/call`.
- Reads come straight from the `Store`. Writes are checked in `mstodo-mcp` (ids, dates, writable lists), then run through `edit_task` / `create_task` like a click: shown at once, `Pending`, outbox when offline. `add_task` answers once the server made the task, or with its `local-…` id when it waits in the outbox.
- The socket is owner-only (0600). Windows refuses MCP: its loopback port is open to every local user.
- Requests wait for the 500 ms tick.

## UI
- Three layers (ADR-029). `app/`: all behavior, no Rune views: `State`, edits, sync, keys, palette, settings, and view-models (`NavVm`, `MainVm`, `DetailVm`, `StatusVm`) the views only read. It asks the window for things by queuing an `Effect` (focus, quit, open a URL, opacity) and starts blocking work through `Jobs`. `ui/`: thin Rune views, one file per area, plus `fx::drain` which applies the effects after each handler. `platform/`: sign-in webview, tray, single instance, sound.
- `app/keys.rs`: actions and bindings (one table, also the Ctrl+/ dialog). `ui/theme.rs`: palette and type scale from `app/themes.rs`; `ui/layout.rs`: layout breakpoints.
- Headless checks: `just snap <scene>` renders a canned state (`app/scenes.rs`) to `target/snap/<scene>.png`; `ui/tests.rs` presses real elements with Rune's `Runtime`.
- Task titles: `mstodo_core::highlight` finds the `word:` badge and inline tokens (display only); `titles.rs` draws them with theme colors pushed to 4.5:1, and a badge click filters the view (ADR-023).
- Layout follows the window width every frame (ADR-022): Wide (≥ 1040) sidebar + list + detail pane; Medium (≥ 640) the details replace the list; Narrow the sidebar is a drawer from the title bar.
- `~/.config/mstodo-rs/ui.toml` (`mstodo_core::ui_settings`): `theme` (`system`, `light`, `dark` or a theme name), `font` (family, absent = theme default), `font_size`, `unfocused_opacity` (0-100 in steps of 5, 100 = off), `default_list` (`important`, `planned` or a list id; absent = My Day; a list that is gone falls back to My Day).
- Themes come from the user's machine, never the repo: kitty's `kitten themes` cache and custom `.conf` files (`mstodo_core::kitty`, parsed into `app::themes` definitions) and `~/.config/mstodo-rs/themes/*.json`, registered at start off the UI thread. Muted and danger text are pushed to 4.5:1 on the active theme's surfaces (`mstodo_core::contrast`).
- Unfocused translucency: the focus hook sets the window opacity (`Tx::set_window_opacity`) to the chosen value while unfocused.
- The window size and maximized state are restored on start (`window.toml` in the XDG state dir, ADR-024): saved after a resize pauses and on quit, clamped to the display and to the 360x480 minimum. No position (Wayland).

## Libraries
| Need | Crate | Why |
|---|---|---|
| UI | `rune` (git, pinned rev) | GPU-rendered Elm-style UI: `view(&State) -> El`, text inputs, popup menus, tray, headless `--snap/--tree/--script`. Not on crates.io; its `[patch.crates-io]` block is repeated in the root `Cargo.toml` |
| HTTP | `ureq 3` | Blocking, no tokio; runs on worker threads, SSE on its own thread |
| Dates | `jiff 1` | IANA time zones from the system: My Day "today", Planned grouping, UTC reminders |
| Data | `serde`, `serde_json`, `toml` | Models, snapshot, config in `~/.config/mstodo-rs/` |
| Ids | `uuid` (v4) | `X-Todo-Request-Id`, `CreatedWithLocalId` |
| Errors | `thiserror 2` (api), `anyhow` (core, ui) |  |
| Reminders | `notify-rust 4` | Desktop notifications over D-Bus |
| Tray | `ksni 0.3` | StatusNotifierItem, no GTK |
| Single instance, CLI flags (ADR-010) | `std::os::unix::net` | Socket in `$XDG_RUNTIME_DIR` |
| Logs | `log`, `env_logger` | Rune logs through `log` |

Not used: tokio, SQLite, an HTML crate (notes are shown as plain text).

## Tests
- `mstodo-api`: fixtures sanitized from the test-list captures; PATCH bodies must equal what the web app sent. `cargo run -p mstodo-api --example smoke` runs live against a throwaway list.
- `mstodo-core`: unit tests for smart lists, rollback, snapshot.
- `mstodo-ui`: `CHECKLIST.md` by hand, a few `TestAppContext` view tests.
