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

## ADR-009: TOML for config and settings
Status: accepted (2026-11-26), refines ADR-004
Decision: `~/.config/mstodo-rs/config.toml` (`[shortcut_keys]`, `[theme]`) and `settings.toml` (snake_case keys), not JSON.

## ADR-010: Global shortcuts as CLI flags
Status: accepted (2026-11-26)
Context: The target runs GNOME on Wayland, which gives apps no global key grabs; Kuro's `globalShortcut` (X11 grabs) does nothing there.
Decision: `mstodo-rs --toggle | --search | --new-todo` reach the running instance through single-instance, for a GNOME keybinding to call. No X11 global-shortcut plugin.
Consequences: The user binds the flags in GNOME Settings by hand. Kuro's "Enable Global Shortcut Keys" item, its setting and the `global-*` shortcut keys are dropped (decided 2026-11-26).

## ADR-011: Smaller deliberate changes in menus
Status: accepted (2026-11-26)
Decision: Hide Tray Icon applies live (no restart dialog). Custom Theme gets its `toggle-custom-mode` shortcut in the View menu (Kuro never bound it). The shortcut reference lists the shortcuts in effect, not a fixed list. Invalid shortcuts in config.toml are logged and skipped. Kuro's project links (homepage, issues, gitter, license) are left out: they point at Kuro. Edit menu has no "paste and match style" / "delete" (no GTK equivalent).

## ADR-012: Window opacity and Pin on Top (new features, not in Kuro)
Status: opacity part superseded by ADR-013; Pin on Top accepted (2026-11-26)
Decision: View > Opacity (100/90/80/70/60/50%), saved as `opacity` in settings.toml (clamped 0.2..=1.0). The window is always created transparent and the page root gets CSS `opacity`, so the desktop shows through. Tray gets "Pin on Top", the same setting as View > Always on Top (Ctrl+Shift+P).
Consequences: A transparent window on every start; if WebKitGTK renders badly with it, make transparency apply only after restart.

## ADR-013: No window transparency
Status: accepted (2026-11-26), supersedes the opacity part of ADR-012
Context: The user tried View > Opacity and found it ugly.
Decision: Removed: no Opacity menu, no `opacity` setting, the window is opaque again.

## ADR-014: No menu bar; FAB in the page and a settings window
Status: accepted (2026-11-26), supersedes the menu bar of ADR-003 and the menu parts of ADR-011
Context: The user wants the GTK menu bar (File/Edit/View/Help) gone.
Decision:
- No menu bar. `ui/inject.js` (initialization script, acts only on to-do.live.com) adds a FAB (bottom right) with: Settings…, Pin on top, zoom, side bar, dark theme, reload, shortcuts, sign out, exit.
- Settings live in their own window, `ui/settings.html` (checkboxes, zoom, edit config.toml).
- Keyboard shortcuts move from menu accelerators to `ui/inject.js`. `src/keymap.rs` builds the table from config.toml (validated with muda, as `ctrl+shift+KeyT` = `event.code`) and the script matches keydown in the bubble phase, after the page.
- One action id namespace (`cmd:<page command>`, `check:<setting>`, `zoom-in`, `exit`, ...) in `menu::dispatch` serves tray, FAB, shortcuts and the settings window.
- IPC: an app manifest exposes only `action` and `get_state`; `capabilities/todo-page.json` grants them to https://to-do.live.com/* in the main window, `capabilities/settings.json` to the settings window. No plugin command is reachable from either.
Consequences: Script on Microsoft's page can quit the app, flip settings, zoom or open config.toml; nothing beyond the dispatch ids. The "Show Menu Bar" feature and `menu_bar_hidden` setting are gone. Stage 4 is split: 4a (this) and 4b (themes, modes, auto night, external links).

## ADR-015: Work accounts, hidden shell header, compact default size
Status: accepted (2026-11-26)
Context: The user's work account is redirected from to-do.live.com to to-do.office.com, so the page script and its IPC grant (live.com only) never ran there. The user wants Microsoft's shell header gone and a compact window.
Decision: The page script and `capabilities/todo-page.json` cover both to-do.live.com and to-do.office.com. `#O365ShellHeader` is hidden by CSS and shown only while search (which lives in it) has focus, and for sign-out. Default window size is 680x960, capped at 90% of the work area; a saved size still wins.
Consequences: The header's other buttons (app launcher, help, notifications, account menu) are not reachable by mouse.

## ADR-016: Own icon and a local Arch package
Status: accepted (2026-11-26)
Decision: New icon `icons/mstodo-rs.svg` (checklist with an orange check), replacing Kuro's; `icons/icon.png` (512) and `icons/tray.png` (64) are rendered from it with rsvg-convert. `packaging/arch/PKGBUILD` builds this checkout (`--features custom-protocol`, release profile thin LTO + strip), runs the tests, and installs the binary, `packaging/mstodo-rs.desktop` (actions: New To-Do, Search), the icon and LICENSE (Kuro's MIT notice kept).

## ADR-017: Cargo workspace
Status: accepted (2026-11-27)
Context: A native GPUI client on the To Do web backend (`docs/todob2-api.md`) is planned next to the Tauri wrapper.
Decision: The repo is a virtual workspace (`crates/*`, shared version/edition/license and release profile). The Tauri wrapper moves to `crates/mstodo-tauri` (package `mstodo-tauri`, binary still `mstodo-rs`, so the .desktop file, PKGBUILD and GNOME keybindings keep working). New crates are named `mstodo-*`. `just` recipes and the PKGBUILD build with `-p mstodo-tauri`.

## ADR-018: Native GPUI client on the To Do web backend
Status: accepted (2026-11-27)
Context: The user wants a native client. Graph's To Do API is closed by the organization. The web app's own API (`substrate.office.com/todob2`) was captured from the official app (`docs/todob2-api.md`); its tokens belong to Microsoft's SPA client and refresh only from the `to-do.office.com` origin.
Decision: New crates `mstodo-api`, `mstodo-core`, `mstodo-ui` (binary `mstodo`) as in `docs/ARCHITECTURE.md`. UI on gpui-kit 0.11 (chosen by the user). Tokens come from `mstodo-rs --token-broker`, a hidden window on the existing WebKitGTK session. An offline snapshot is kept on disk (user agreed 2026-11-27).
Consequences: Depends on an undocumented API that can change; contained in `mstodo-api`. Task data is stored at rest in `~/.cache/mstodo-rs/`. The wrapper and the native client cannot run at the same time. Attachments, moving tasks, categories, groups and sharing wait for new captures.

## ADR-019: Wrapper removed; `mstodo-tauri` becomes `mstodo-broker`
Status: accepted (2026-11-27)
Context: The native client replaced the Kuro-port web wrapper (main window, injected FAB/shortcuts, menus, tray, settings, config). Only the token broker (ADR-018) is still used.
Decision: `crates/mstodo-tauri` is now `crates/mstodo-broker`, binary `mstodo-broker`, and contains only the broker, its page script and capability. Wrapper code and the dialog, opener, clipboard, autostart, muda and toml dependencies are gone. The binary always runs as the broker, so the `--token-broker` flag is dropped and `Broker::spawn` passes no argument. The single-instance plugin stays: two brokers must not share the WebKit data dir. The Tauri `identifier` stays `dev.v0idbr.mstodo-rs`, because the signed-in WebKitGTK session lives in the data dir derived from it; changing it signs the user out. The Arch package keeps the name `mstodo-rs` and ships `mstodo-broker` and `mstodo`.
Consequences: The old `mstodo-rs` binary, its desktop entry, `~/.config/mstodo-rs/{config,settings}` and the autostart entry are no longer used; the user may delete them. `product name` in `tauri.conf.json` stays `mstodo-rs`.

## ADR-020: Task list: detail on purpose, accordion sections, sounds
Status: accepted (2026-11-27)
Context: Clicking a row or its checkbox opened the detail pane; completed tasks sat in one flat list; no audio feedback.
Decision: The pane opens only from a per-row detail button (it closes the pane on the open task); row and checkbox clicks do not select. The list has two plain-element sections, open ("Tasks") and "Completed", with counts, in-memory state (completed collapsed), hidden when empty; gpui-kit's `Accordion` is bordered, keeps its own state and allows one open item by default, so it fits worse. `Store::sections` holds each row's section during the 1.5 s freeze, so completing does not move it. Sounds: `canberra-gtk-play -i message-new-instant|complete`, spawned and forgotten (`sound.rs`), played when the server confirms a create or a completion (not a reopen); silent, logged once, if the binary is missing.
Consequences: Sounds come after the round trip, so they lag the click by one request. Section state is global, not per list. Needs `libcanberra` for sound.

## ADR-021: Keyboard shortcuts as GPUI actions with a separate keyboard cursor
Status: accepted (2026-11-27)
Context: The detail pane opens on purpose (ADR-020), so the keyboard needs its own notion of "the current task", and letter keys (j k s, Space, Delete) must not fire while typing.
Decision: One table (`keys.rs`) builds the `KeyBinding`s and the rows of the Ctrl+/ dialog. The root element holds the focus and the `TodoApp` context. Ctrl combos, F-keys and Esc bind to `TodoApp`; arrows, j k, s, Space, Enter and Delete bind to `TodoApp && !Input`, because gpui-component marks every text input with the `Input` context. The keyboard cursor (`TodoApp::cursor`, ring on the row) is separate from `selected` (detail pane open); it moves over the visible rows, skipping collapsed sections (`mstodo_core::nav::step`), and resets on a list change. Ctrl+1..9 index `Store::nav_views` (three smart lists, then the sidebar lists). Esc: leave a focused control, else close the details, else drop the ring. The task list's scroll area is now flat (headers and rows as direct children) so `ScrollHandle::scroll_to_item` can follow the cursor.
Consequences: Space on a focused button or Enter in an input keep their own meaning. After Space completes a task in a collapsed "Completed" section the cursor row disappears; the next arrow key starts at the first row. A shortcut listed in `keys.rs` but shadowed by gpui-component's own binding in some control would only show in the manual check.

## ADR-022: Responsive layout, themes (kitty), font, translucency while unfocused
Status: accepted (2026-11-27), narrows ADR-013 for the native client
Context: The user wants the window usable tall and narrow (portrait monitor, half-screen tiling), a choice of theme and font, and the window see-through while it is not focused. Themes are the main goal: every `kitten themes` theme must be offered.
Decision:
- Layout from the window width (`look::layout`): Wide ≥ 1040 px (sidebar 260 + list ≥ 420 + detail 360), Medium ≥ 640 (sidebar + one column; the details replace the list, with a Back button), Narrow below (one column; the sidebar is a drawer from a title bar button or Ctrl+B, over a scrim; the status line moves under the list). Minimum window 360×480. Esc closes the drawer before the details.
- Settings in `~/.config/mstodo-rs/ui.toml` (`mstodo_core::ui_settings`: owner-only, atomic; missing or invalid file gives defaults, an invalid one is left alone and kept as `ui.toml.invalid` only when the dialog saves over it). Dialog: title bar gear or Ctrl+,; Selects for theme, font and default list, then sliders for text size and opacity, labels above the controls so it fits 360 px. gpui-component's `Settings` page was not used: it brings a resizable sidebar with search for four fields.
- Themes: System / Light / Dark (gpui-component defaults), then every kitty theme and every JSON theme set in `~/.config/mstodo-rs/themes/`, each marked (light)/(dark). kitty themes are read at start, off the UI thread, from the user's own `~/.cache/kitty/kitty-themes.zip` and `~/.config/kitty/themes/*.conf` (`mstodo_core::kitty`) and registered with `ThemeRegistry::load_themes_from_str`; user JSON files are registered first and win a name clash. No theme is bundled in the repo or the binary: kitty's collection mixes licenses (GPL-3.0 repo, per-theme MIT/GPL/CC/...), this project is MIT. Without kitty themes the dialog says to run `kitten themes` once. No hot reload of the themes dir (`ThemeRegistry::watch_dir` rebuilds the registry from that dir alone and would drop the kitty themes); reopen the app after adding a file.
- Readability is enforced on whatever theme is active: muted text and the danger color are moved toward the text color until they reach 4.5:1 on every surface they sit on (`mstodo_core::contrast`); the default light theme's row meta text was 3.8:1.
- Unfocused opacity: off (100%) by default, 90/80/70/60%. While unfocused and below 100%, the window background becomes `Transparent` and the theme's surface colors get that alpha; muted text is drawn at full strength. Focus restores the opaque window (and subpixel text). 60% is the floor: with the default themes, body text stays ≥ 4.5:1 over a white or black desktop when the compositor blends in sRGB space (worst case computed: 5.0:1 dark, 6.9:1 light at 60%).
Consequences: A saved kitty theme shows the system theme for the ~0.2 s the collection takes to load. ADR-013's "no transparency" stays true while the window is focused. Theme files' `font.size` is overridden by the Text size setting; their `font.family` applies when the font is "Theme default". The 4.5:1 floor assumes sRGB blending by Mutter; with linear blending text on a dark theme over a bright desktop drops under 4.5:1 below ~85%.

## ADR-023: Task titles are colored for display only; the badge filters the list
Status: accepted (2026-11-28)
Context: The user wants "syntax highlighting" so a list of titles like `ux: keyboard shortcuts` or `cek server ip 192.0.2.10 ...` is easier to scan.
Decision:
- `mstodo_core::highlight` is a hand-written scanner (no regex dependency): a leading `word:` prefix and, in the rest, `#tag`/`@name`, ticket numbers (5+ digits as a whole word), IPv4, URLs, paths, `` `code` `` and the keywords urgent/blocked/`!!`/wip. The stored and sent title is never changed; the detail pane's title stays a plain input.
- A prefix needs 1-12 letters/digits/`-`, a letter first, whitespace after the colon and text after it, so `12:30 ...`, `http://...` and `key:value` get no badge. A path needs a `/` and either a `/`, `~/`, `./` start or a file extension (`dan/atau` and a bare `main.rs` are plain text).
- Colors come from the active theme (`titles.rs`) and every one is moved toward the text color until it reads 4.5:1 on the row surfaces (badge text: on the hover tint too), with the same `mstodo_core::contrast` as ADR-022. Completed rows keep the muted strike-through look; their tokens keep the mono font and code background but not the hues.
- Clicking a badge, or `f` on the ringed row, filters the current view to that prefix (`TodoApp::prefix_filter`, applied in `sections()`, so keyboard navigation and the section counts follow it). A chip under the list header clears it; so do Esc (after the drawer and the details) and changing view. Sidebar counts stay unfiltered.
- A clicked URL opens with `cx.open_url`; badge and URL clicks stop propagation so the row does not also take the click.
Consequences: Titles are re-scanned on every render (a few dozen bytes each, no allocation beyond the spans). Unknown prefixes get a color from a hash, so two prefixes can share one. `f` is an addition the brief did not list: without it the badge filter would be mouse-only.

## ADR-024: The window size is remembered
Status: accepted (2026-11-28)
Decision: Width, height and maximized (the restore size while maximized) are written to `$XDG_STATE_HOME/mstodo-rs/window.toml` (`mstodo_core::window_state`), apart from the hand-edited `ui.toml`, because it is machine-written state. Saved once resizing has paused for 0.6 s, and on quit. On start the size is clamped to the layout minimum (360x480) and to the display, so a smaller monitor than last time still gives a window that fits; an unreadable file means the default 1100x760. No position: Wayland does not tell an app where its window is.
Consequences: `primary_display()` is `None` on Wayland at startup, so the display comes from `cx.displays()`; without that a 5000x4000 file made the compositor maximize the window and saved that. A size above the display is cut to the display size, which on a panel-bearing desktop can reach under the panel; the user resizes once.

## ADR-025: Nothing typed is dropped; a partial sync says so
Status: accepted (2026-11-28), from the 2026-11-28 UI review (`.unslop-anything/visits/`)
Decision: Leaving the detail pane (Esc, Close, Back, another task, another list, title losing focus) saves a changed note and title first (`flush_detail`); "Save note" stays. A list that fails to reload keeps its previous tasks (`Store::keep_tasks_from`), the sync shows "Couldn't refresh <list>" instead of "Synced", and the offline snapshot keeps the old tasks. Failed saves and partial syncs also raise a notification (`toast`), not only the sidebar status line. Secondary text of kitty themes (`muted.foreground`) is moved toward the text color until it reads 4.5:1 on the page, a row and the selected row. Overdue is its own span in a readable danger color. Row controls get accessible names (AccessKit/AT-SPI is in the build). Custom lists use a `List` icon registered through `icon_assets!` (`assets.rs`), not the hamburger `Menu`; the sidebar header "To Do" is gone (the title bar names the app).
Consequences: Switching tasks can send a PATCH for the one just left; it goes through the usual per-task queue. Themes whose own text/background are below 4.5:1 stay as the theme authors made them.

## ADR-026: Sidebar in three groups; custom lists are sortable and deletable in place
Status: accepted (2026-11-28)
Decision: The sidebar is built from our own rows (`nav_row`, `list_row`), not gpui-component's `Sidebar`, whose menu items cannot be dragged. Three groups with a rule between them: smart lists (My Day, Important, Planned), the service's lists (default list, Assigned to me, Flagged email, in that order: `Store::system_folders`), and the user's lists (`Store::custom_folders`, by `OrderDateTime`). Only the user's lists can be dragged onto another row to sort, and have a right-click menu: Move up, Move down (the keyboard-free-of-drag way), Delete list (with the confirm dialog). A move is a PATCH of `OrderDateTime` (`mstodo_core::order::reorder`: halfway between the new neighbours, else a fresh sequence 10 s apart); the server accepts it and sorts by it (`just smoke`, 2026-11-28).
Consequences: Ctrl+1..9 and Ctrl+Up/Down follow the new order (service lists first). The web app orders lists the same way as far as the smoke test shows; its own drag was not captured. Lists have no keyboard focus ring in the sidebar yet; Ctrl+1..9 and the menu items cover keyboard use.

## ADR-027: The broker without Tauri, inside the app process
Status: accepted (2026-11-28), supersedes the broker process of ADR-018 and the binary of ADR-019; narrows ADR-005
Context: On macOS the Tauri broker showed as a second app (own Dock icon), and before sign-in the app hung at "Connecting": WebKit freezes a page whose view is not in a visible window, so the hidden To Do page never booted, never redirected to the login and never showed its window. A signed-out session also lands on a "Welcome to To Do" page that waits for a click instead of redirecting.
Decision:
- `mstodo-broker` is a library (wry, no Tauri); the binary, its stdin/stdout protocol, capabilities and the single-instance plugin are gone. `mstodo_api::Broker` is a pair of channels (tokens in, refresh out); `Session::connect` hands the broker back on failure so a retry reuses the page.
- macOS (`macos.rs`): a WKWebView added as a 1x1 px child of the GPUI window hands over tokens (never hidden: WebKit would freeze it); background throttling off; Safari user agent. When it needs the user, a separate fixed-size GPUI window "Sign in to Microsoft To Do" opens with a second webview on the same (process-wide) data store; its first token closes it and the 1x1 page loads To Do again. The To Do page focuses its own inputs, and WebKit then makes the 1x1 view the main window's first responder: shortcuts still reach GPUI, typed text does not. `poll` hands the first responder back to the GPUI view whenever the page holds it. Two To Do pages in one process share the work (the second may make no todob2 request), so the sign-in window closes on a token from either page or when its page comes back to To Do from a login page. Driven from `TodoApp::tick`. Closing the main window quits even while the sign-in window is open.
- Linux (`linux.rs`): WebKitGTK through wry `build_gtk` on a `mstodo-broker-gtk` thread, its own window hidden unless signing in, closing it only hides it. Same WebKit data dir as Tauri (`~/.local/share/dev.v0idbr.mstodo-rs`), so no new sign-in.
- Shared (`page.rs`, `webview.rs`, `ui/broker.js`): IPC by `window.ipc.postMessage` JSON, accepted only from https To Do pages, main frame only. The sign-in page shows when, for 3 s (`page::Debounce`, so the silent SSO round trip of every start does not flash it), a main-frame load has finished off the To Do hosts (any IdP, not a login-host list) or when the script sees no token 10 s after load (`idle`); Linux hides it again on a To Do load or a token, macOS closes its window on a token. The status line offers "Show sign-in page" after 20 s without a token or after a failed connect.
- macOS is supported from `cargo run` (`just run`); no .app bundle yet.
Consequences: One process and one Dock icon. On macOS a minimized window may still delay a token renewal (the next sync recovers). A future .app bundle gets its own WebKit data store, so one new sign-in. `just smoke` runs on Linux only. A signed-in page that needs over 10 s for its first todob2 request briefly shows itself.

## ADR-028: Download kitty's theme collection when kitty has none
Status: accepted (2026-11-28), extends ADR-022
Context: The theme list was empty unless the user had run `kitten themes` in kitty.
Decision: When `~/.cache/kitty/kitty-themes.zip` is missing, `mstodo_core::kitty::load_all` downloads the same collection from the URL `kitten themes` uses (`codeload.github.com/kovidgoyal/kitty-themes/zip/master`, ureq, already in the tree) into `~/.cache/mstodo-rs/kitty-themes.zip`, off the UI thread. The download is kept only if it opens as a zip. kitty's own zip still wins when present.
Consequences: Still nothing bundled in the repo or the binary, so ADR-022's license reasoning holds. One request to GitHub on the first start without kitty's cache. The copy is never refreshed (delete it to update). Offline: no kitty themes, and the settings dialog says the download failed.

## ADR-029: Draw the window with Rune instead of GPUI
Status: accepted (2026-12-13), supersedes the GPUI part of ADR-017
Context: GPUI is pinned through gpui-kit and drags in a large dependency tree, and the app needed widgets it lacks. Rune renders on wgpu, takes a plain `view(&State) -> El`, and can render any state to a PNG or a UI tree without a display, so the UI can be checked headlessly.
Decision: `mstodo-ui` is rewritten on Rune, pinned to one git rev with Rune's `[patch.crates-io]` block repeated in the root `Cargo.toml`. Behavior lives in a UI-free `app/` layer (state, edits, sync, keys, view-models, effects, jobs); `ui/` holds thin views; `platform/` holds sign-in, tray, instance and sound. `mstodo-api`, `mstodo-core` and `mstodo-mcp` are untouched.
Consequences: Date picker, selects, sliders and drag-sorting are replaced by a typed date, searchable choosers, steppers and Move up / Move down. Rune is pre-release: bumping the rev is manual. Tests drive real elements with Rune's `Runtime`, and `just snap` renders scenes headlessly. Not verifiable here and to be walked through with CHECKLIST.md on each OS: the sign-in webview on macOS and Windows, tray, notifications, IME.
