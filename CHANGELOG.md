# Changelog

## 0.6.2 (2026-12-14)

### Fixed
- On Windows, opening the release build of mstodo no longer opens a console window alongside the app.
- Restore Windows and macOS builds by attaching the sign-in webview once the Rune window is ready.

## 0.6.1 (2026-12-14)

### Changed
- In LISTS mode, press `dd` or `Delete` to delete a custom list. In the confirmation dialog, press `Enter` to delete or `Esc` to cancel.
- Task badges now sit below the title, alongside dates and notes. List headers have more space above the task count.

### Fixed
- Long names wrap inside task rows, detail titles, steps and notes.
- Sync retries after HTTP 503 with increasing delays. Changes that receive a 503 stay in the offline queue for the next attempt.

## 0.6.0 (2026-12-14)

### Changed
- The window is drawn with Rune instead of GPUI (ADR-029). Same features and keys. Differences: the due date is typed (`2026-12-31`) instead of picked, the theme, list, font and update choices open a searchable chooser, text size and opacity use − / + buttons, and list order changes through the list menu (Move up / Move down) instead of dragging.

## 0.5.0 (2026-12-03)

### Added
- Offline outbox: changes made without a connection show at once, are kept across restarts and are sent after the next connect.
- MCP server `mstodo-mcp` (Linux and macOS): AI agents can read lists and add or update tasks through the running app. Nothing is deleted.

### Fixed
- Without `XDG_RUNTIME_DIR` (macOS) a second launch now finds the running app instead of starting another one.

## 0.4.1 (2026-11-29)

### Added
- Custom lists can wear an icon: right-click a list › Icon. Kept in `ui.toml`, not synced.
- `Ctrl+D` / `Ctrl+U` move the cursor half a page down / up.

### Changed
- Sidebar and list header icons take colours from the theme's palette; the header shows the list's icon instead of `#`.
- Details redone as front matter: `status`, `due`, `remind`, `repeat`, `my_day`, `important`, `list`, `tags`, each value clickable; `[x]` steps, a quote-style note, `[d]elete`.
- Sidebar names in kebab case (`my-day`), a plain `+ new-list` field.
- Tidier command palette and shortcuts dialog (14 px, key caps, sections).

## 0.4.0 (2026-11-29)

### Added
- Keyboard first, vim style: `gg`/`G`, `h`/`l` between lists, tasks and details, `x` done, `e` rename, `t` My Day, `dd` delete, `o`/`a` new task, `D`/`r`/`R` due, reminder, repeat. The status bar shows `NORMAL`, `INSERT` or `LISTS`.
- Command palette (`Ctrl+K`, `:`, `/`): jump to any list, set due dates, reminders and repeats, run any action.
- Update check: at startup the app looks for a newer GitHub release and offers its download in the status bar. Settings › Updates turns it off.
- Windows build: WebView2 sign-in, tray, single instance, a zip in the release.
- Settings › Default list: the list shown at startup.

### Changed
- Developer look on top of the active theme: monospace font by default, `# list` header, numbered rows, card rows in a narrow window, front matter style details, an editor-like status bar.
- Release builds use fat LTO, one codegen unit and abort on panic: the binary is about 40% smaller.

## 0.3.4 (2026-11-29)

### Added
- macOS: a pin button next to Settings keeps the window on top of the others (not saved between runs).
- The unfocused opacity goes from 0 to 100% in steps of 5 (it stopped at 60%). Text fades with the window, and the change eases in and out over 150 ms.

### Changed
- About says "by brilyyy" and shows the app icon in every build (the v0idfunc logo is gone).

## 0.3.2 (2026-11-29)

### Added
- `just dist mac` (dmg) and `just dist linux` (tar.gz, pacman package, deb) build release packages into `dist/`.

### Fixed
- macOS: the sign-in window no longer closes before you have signed in, which made the login come back several times. It closes on a token, or once To Do has stayed open 5 s after a login page.
- macOS: the close button hides the app (Dock icon stays, click it to bring the window back) instead of quitting. Ctrl+Q quits.
- macOS: Ctrl+A selects all in the detail pane's inputs (it used to move to the start of the line; Cmd+A already selected).

## 0.3.1 (2026-11-28)

### Changed
- Settings: text size and the unfocused opacity are sliders. Dragging applies at once, releasing saves.
- The detail pane and the narrow layout's sidebar drawer slide and fade in. GPUI skips this when the system asks for reduced motion.
- New app icon (pixel checkmark with a prompt). It is the Dock icon of macOS release builds (on a transparent margin, so it matches the size of other apps), the packaged icon on Linux (`hicolor/512x512/apps/mstodo-rs.png`; the old SVG and `just icons` are gone) and the About logo in release builds. Debug builds keep the v0idfunc logo in About.
- Internal: `mstodo-ui`'s `app.rs` (2,500 lines) is split into `app/` modules (sync, edits, cursor, lists, settings, sidebar, task list, detail, chrome) with no behavior change.

## 0.3.0 (2026-11-28)

### Added
- Themes: without `kitten themes`, kitty's theme collection is downloaded once into `~/.cache/mstodo-rs/kitty-themes.zip` (ADR-028).
- The v0idfunc logo in the About dialog.

### Fixed
- macOS: typing in the main window works after sign-in. The hidden To Do page used to grab the keyboard when it focused its own inputs. Shortcuts still worked, letters did not.
- The sign-in window no longer flashes on every start (silent SSO), and it closes once you are signed in.
- macOS: sounds play through `afplay` (system Pop and Glass) instead of failing on the missing `canberra-gtk-play`.

## 0.2.0 (2026-11-28)

### Changed
- The token broker no longer uses Tauri and no longer runs as a separate `mstodo-broker` process. The sign-in page now lives inside `mstodo` (ADR-027):
  - macOS: a hidden 1x1 webview inside the app window. There is one Dock icon, and a separate "Sign in to Microsoft To Do" window opens only when you need to sign in, then closes by itself.
  - Linux: WebKitGTK on its own thread, with a window that shows only for sign-in. It reuses the existing session, so you don't sign in again.
- The Arch package ships only `/usr/bin/mstodo`.
- `just smoke` now runs `cargo run -p mstodo-broker --example smoke` and works on Linux only.

### Fixed
- macOS: the app no longer hangs at "Connecting…" before sign-in. The hidden page used to be frozen by WebKit, so the login never appeared.
- The signed-out "Welcome to To Do" page and company sign-in pages (ADFS, MFA) are now shown instead of waiting forever. The status line offers "Show sign-in page" after 20 s without a token.

## 0.1.0 (2026-11-28)
- First release: native GPUI client on the To Do web backend (ADR-017 to ADR-026). It replaces the Kuro-port Tauri wrapper.
