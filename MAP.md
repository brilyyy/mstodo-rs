# Port map

Goal: Kuro (Electron) rewritten as a Tauri v2 app for Arch Linux. Decisions: `DECISIONS.md` (ADR-001..008).
Reference source: `~/Dev/kuro` (commit 9803507).

## Stages (checkpoint after each, ADR-008)

| # | Stage | Kuro source | State |
|---|-------|-------------|-------|
| 1 | Spike: login + sync in WebKitGTK | `index.js` (window, loadURL) | done 2026-11-26: login, sync, session persist confirmed by user |
| 2 | Window + config + settings: size/min size, last window state, hide on close, single instance, Accept-Language, launch minimized, always on top | `index.js`, `win.js`, `config.js`, `configs/linux.js`, `settings.js`, `file.js`, `util.js` | done 2026-11-26: 7 unit tests, smoke run; see CHECKLIST.md |
| 3 | Menus + shortcuts + tray + global shortcuts + dialogs | `menu/*`, `keymap.js`, `tray.js`, `dialog.js` | open |
| 4 | Injected script + themes: nav actions, zoom, list jump, mode toggles, auto-night, external links, CSS | `browser.js`, `nav.js`, `mode.js`, `time.js`, `style/*.css` | open |
| 5 | Auto-launch, update check, downloads, context menu, PKGBUILD | `startup.js`, `update.js`, `url.js`, electron-dl, electron-context-menu | open |

## Differences from Kuro
- Accept-Language header is not set by hand: WebKitGTK sends the system locale already.
- `lastURL` is not stored: Kuro wrote it but never read it.
- Invalid `config.json`: kept as is, defaults used (Kuro crashed). Unparsable `settings.json`: moved to `.bak`.
- Window position is not restored on Wayland (compositor decides).

## Out of scope
Windows, macOS, snap/flatpak/nix packaging, Kuro config compatibility (ADR-004, ADR-005).

## Open questions
- None.
