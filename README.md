<div align="center">

<img src="crates/mstodo-ui/assets/mstodo.png" width="128" height="128" alt="mstodo icon: a pixel checkmark with a terminal prompt">

# mstodo

**Microsoft To Do, as a native desktop app you can drive from the keyboard.**

Written in Rust with [Rune](https://github.com/anomalyco/rune). No Electron, no browser tab.

[![License: MIT](https://img.shields.io/badge/license-MIT-0b0b2b?style=flat-square)](LICENSE)
[![Rust 2024](https://img.shields.io/badge/rust-2024_edition-7c5cff?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Linux](https://img.shields.io/badge/linux-Arch_package-5ee6a8?style=flat-square&logo=archlinux&logoColor=white)](packaging/arch/PKGBUILD)
[![macOS](https://img.shields.io/badge/macOS-from_source-8fa8ff?style=flat-square&logo=apple&logoColor=white)](#macos)
[![Windows](https://img.shields.io/badge/windows-zip_(untested)-7cc4ff?style=flat-square&logo=windows&logoColor=white)](#windows)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/media/my-day-light.png">
  <img src="docs/media/my-day-dark.png" width="100%" alt="My Day in mstodo with the launch page task selected, two of three steps complete, a reminder and a note">
</picture>

</div>

---

```text
> j j space      complete the third task
> ctrl+t         add it to My Day
> ctrl+2         jump to Important
```

mstodo talks to the same service as the To Do web app (`to-do.office.com`), so it works with
work and school accounts where the Microsoft Graph API is blocked by the organization. Your
lists, steps, reminders and My Day stay in sync with the phone and web apps.

> [!NOTE]
> mstodo is an unofficial client. It is not affiliated with or endorsed by Microsoft.

<details>
<summary>More screenshots · Compact layout and command palette</summary>

<p align="center">
  <img src="docs/media/compact.png" width="35%" alt="Studio tasks in a narrow window with the task input at the bottom">
  <img src="docs/media/commands.png" width="63.33%" alt="Command palette filtered to due date actions">
</p>

</details>

## What it does

- Smart lists (My Day, Important, Planned) and your own lists, with create, rename and delete
- A detail pane for steps, due date, reminder, repeat, notes and My Day
- Edits show at once and save in the background; a failed save rolls the task back
- Changes made on other devices arrive live
- The last synced state opens instantly, even offline
- Reminder notifications, a tray icon on Linux, and one running instance
- A layout that follows the window: three columns when wide, a drawer when narrow
- Task titles are colored: a leading `word:` becomes a badge you can click to filter, and
  `#tags`, `@names`, ticket numbers, IPs, URLs, paths and `` `code` `` stand out
- Every theme from kitty's theme collection, plus your own, with font, text size and
  translucency while unfocused
- macOS: a pin button keeps the window on top; the opacity while unfocused goes from 0 to 100%

## Keyboard

Every action has a key, vim style: letter keys act on the list, and they type while a field has focus (the status bar says `NORMAL` or `INSERT`). `?` shows this table inside the app.

| Keys | Action |
|---|---|
| `Ctrl+K`, `:` or `/` | Command palette: jump to a list, run any action |
| `Ctrl+N`, `o` or `a` | Add a task |
| `Ctrl+L` | New list |
| `↑` `↓` or `k` `j` | Move between tasks |
| `g g` / `G` | First / last task |
| `Ctrl+D` / `Ctrl+U` | Half a page down / up |
| `h` / `l` | Lists ◂ tasks ▸ details; on the lists, `j` `k` change the list |
| `Enter` | Open or close the details |
| `x` or `Space` | Complete or reopen |
| `e` | Rename the task |
| `Ctrl+I` or `s` | Important on or off |
| `Ctrl+T` or `t` | Add to or remove from My Day |
| `D` / `r` / `R` | Due date / reminder / repeat (opens the palette at those) |
| `f` | Show only tasks with this task's prefix (`Esc` clears) |
| `d d` or `Delete` | Delete the task, or the selected custom list in `LISTS` mode (`h`, then `j` / `k`). Press `Enter` to confirm or `Esc` to cancel. |
| `Ctrl+1` … `9` | My Day, Important, Planned, then your lists |
| `Ctrl+↑` `↓` | Previous or next list |
| `Ctrl+R` or `F5` | Sync now |
| `Ctrl+B` | Show or hide the lists in a narrow window |
| `Ctrl+,` | Settings |
| `?`, `Ctrl+/` or `F1` | This table |
| `Esc` | Leave the input, close the details |
| `Ctrl+Q` | Quit |

At startup the app asks GitHub whether a newer release is out and shows a `⬆ vX.Y.Z` button in the status bar that downloads it. Settings › Updates turns that off; the palette's "check for updates" asks on demand.

Two flags reach a running instance, handy for a global shortcut in your desktop:

```sh
mstodo --toggle     # bring the window up, or minimize it if it is already in front
mstodo --new-todo   # bring it up with the new task input focused
```

## Install

### macOS and Linux

```sh
curl -fsSL https://raw.githubusercontent.com/brilyyy/mstodo-rs/master/install.sh | sh
```

Installs the latest release: `mstodo.app` into `/Applications` (Apple Silicon), or on x86_64 Linux
the pacman or deb package (the tarball into `/usr/local` elsewhere; asks for `sudo`).

### Arch Linux

```sh
git clone https://github.com/brilyyy/mstodo-rs
cd mstodo-rs
just install        # builds the package with makepkg and installs it
```

This installs `/usr/bin/mstodo` and the app icon. Runtime dependencies: `webkit2gtk-4.1`,
`gtk3`, `vulkan-icd-loader`, `libxkbcommon`, `wayland`, `fontconfig`. The tray icon needs a
StatusNotifier host (on GNOME, the AppIndicator extension).

### Windows

Unzip `mstodo-VERSION-windows-x86_64.zip` and run `mstodo.exe`. It needs the WebView2 runtime
(already on Windows 11 and current Windows 10). Closing the window minimizes it to the tray; use
the tray menu or `Ctrl+Q` to quit. Settings and data live under `%APPDATA%\mstodo-rs` and
`%LOCALAPPDATA%\mstodo-rs`. This port is new and untested on real machines: no sounds yet, and
the app has no icon of its own in Explorer.

## Signing in

On first start a small "Sign in to Microsoft To Do" window opens with the regular Microsoft
login, including company SSO and MFA. It closes by itself once you are in. After that, starts
are silent.

The access token lives only in memory and is never written to disk. The sign-in page runs
inside mstodo itself (WebKitGTK on Linux, WKWebView on macOS, WebView2 on Windows), so there is no second app or
browser involved.

## AI agents (MCP)

`mstodo-mcp` is an [MCP](https://modelcontextprotocol.io) server, so an agent such as Claude Code
can read your lists and add or update tasks (Linux and macOS):

```sh
claude mcp add mstodo -- mstodo-mcp
```

Tools: `list_lists`, `list_tasks`, `get_task`, `search_tasks`, `add_task`, `complete_task`,
`set_important`, `set_my_day`, `set_due`. Nothing is deleted. The agent talks to the running mstodo
app (it starts it when needed) and its changes show in the window right away; signing in still
happens there.

## Make it yours

Settings (`Ctrl+,`) are saved to `~/.config/mstodo-rs/ui.toml`. **Default list** picks the list shown at startup (My Day unless you change it; a deleted list falls back to My Day).

- **Themes.** If kitty is installed, its theme collection is used; otherwise mstodo downloads
  it once into `~/.cache/mstodo-rs/`. Your own theme JSON files go in
  `~/.config/mstodo-rs/themes/`.
- **Text size and opacity** are sliders that apply while you drag.
- **Motion.** Panels slide in, unless your system asks for reduced motion.

## Build from source

You need a Rust toolchain and [`just`](https://github.com/casey/just). On Linux, also the
development packages of the dependencies above.

```sh
just run         # run a debug build
just check       # fmt, clippy with warnings as errors, tests
just release     # optimized binary in target/release/mstodo
```

<details>
<summary><b>How it fits together</b></summary>

<br>

| Crate | Role |
|---|---|
| `mstodo-api` | HTTP client for the To Do web backend: models, endpoints, live updates |
| `mstodo-core` | App state without UI: store, smart lists, sync, optimistic edits, offline snapshot |
| `mstodo-broker` | The sign-in page that hands tokens to the app |
| `mstodo-ui` | The Rune app, binary `mstodo` |

More in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), the reasons behind each choice in
[`DECISIONS.md`](DECISIONS.md), and what changed per version in [`CHANGELOG.md`](CHANGELOG.md).

</details>

## License

[MIT](LICENSE) © 2026 Brilyan
