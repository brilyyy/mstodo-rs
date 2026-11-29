# Manual checklist

Only what the automated checks cannot reach (ADR-007). Automated: `cargo test`, plus the smoke run in each stage's notes.

## Stage 1
- [x] Microsoft login works in WebKitGTK
- [x] Task changes sync to other devices
- [x] Session survives an app restart

## Stage 2
- [ ] Closing the window hides it; launching again brings it back
- [ ] Resize, close, quit (Ctrl+C in terminal), relaunch: same size
- [ ] `launchMinimized: true` in `~/.config/mstodo-rs/settings.json`: starts hidden, second launch shows it
- [ ] `alwaysOnTop: true`: window stays on top

## Stage 3 + 4a (no menu bar, FAB, settings window)
- [ ] No menu bar; FAB (⋮) bottom right on the To-Do page (work account: to-do.office.com), not on the login page
- [ ] Microsoft's header bar is gone; Ctrl+F shows it with the search box focused, it hides again when search loses focus
- [ ] Without a saved size (remove `[last_window_state]` from settings.toml) the window opens at 680x960
- [ ] FAB: Escape and a click outside close it; Tab reaches every item
- [ ] FAB > Settings… opens one settings window (a second click focuses it)
- [ ] Settings window: every checkbox saves to settings.toml and survives a restart; tray checkboxes follow
- [ ] Settings window: Launch on start creates/removes `~/.config/autostart/mstodo-rs.desktop`
- [ ] Settings window: Edit opens config.toml; Show lists the shortcuts, Copy copies them
- [ ] Zoom from FAB, settings window and Ctrl+= / Ctrl+- / Ctrl+0 agree and survive a restart
- [ ] Shortcuts reach the page: Ctrl+N new task, Ctrl+L new list, Ctrl+M My Day, Ctrl+Tab next list, Ctrl+1..9 jump, Esc closes details
- [ ] Ctrl+Q asks to exit (or exits at once with "Ask before exit" off); size kept on relaunch
- [ ] Sign out (FAB or Ctrl+Alt+Q) asks, then signs out
- [ ] Ctrl+Shift+R reload, F11 full screen, Ctrl+Shift+I devtools (debug build)
- [ ] Tray (AppIndicator extension): menu works, Settings… opens the window, Hide tray icon hides it live
- [ ] Pin on top (FAB, tray, settings, Ctrl+Shift+P): window stays above others (GNOME Wayland: Q12)
- [ ] `mstodo-rs --toggle` hides/shows the running window

> Sections above checked the Kuro-port wrapper; superseded, the wrapper was removed (ADR-019).

## Native client (N1-N5, `just smoke`, `just native`)
- [x] `just smoke` passes end to end (token from the broker, every call, guessed undo bodies, list cleaned up); note what it prints for realtime events
- [ ] `just native`: first start shows the sign-in window only when the session expired; tasks appear
- [ ] Lists, counts and tasks match the web app (default list, custom lists, Assigned to me, Flagged email)
- [ ] Add a task in a list, in My Day, Important and Planned: it lands in the right place
- [ ] Complete / reopen, important, My Day on/off, due date set/clear, reminder preset/remove, repeat set/never, note save, rename, steps add/check, delete (with confirm)
- [ ] Completing a repeating task shows the next occurrence
- [ ] A change made in the web app shows up within a few seconds (realtime) or 5 minutes (poll)
- [ ] Reminder notification fires at its time while the app runs
- [ ] Restart offline (network down): the last snapshot shows; edits report "not saved"
- [ ] Token renewal: leave it running > 80 minutes, then edit: still saves
- [ ] `mstodo --new-todo` from a second terminal focuses "Add a task"; `mstodo --toggle` minimizes/raises
- [ ] Tray (with the AppIndicator extension): Show, New to-do, Quit
- [ ] Dark/light follows the system setting

- [ ] After the `mstodo-tauri` → `mstodo-broker` rename: `just native` starts without a new sign-in (same WebKit data dir, identifier unchanged); sign-in appears again means the identifier changed by mistake
- [ ] `pacman -Ql mstodo-rs` after reinstall: only `mstodo` in /usr/bin (no `mstodo-broker`, no `mstodo-rs`)

## Broker without Tauri (ADR-027)
- [ ] Linux: `just native` after the upgrade asks for no new sign-in (old data dir reused); no window shows while signed in
- [ ] Linux: signed out, the GTK sign-in window appears; closing it and pressing "Show sign-in page" brings it back
- [ ] macOS: one Dock icon; signed out, a "Sign in to Microsoft To Do" window opens ("Get started"), sign-in incl. MFA works by mouse and keyboard
- [ ] macOS: after sign-in that window closes by itself, "Synced" shows, typing and Ctrl+N / j / k work in the main window; restart needs no new sign-in
- [ ] macOS: closing the sign-in window, then "Show sign-in page" opens it again; closing the main window while it is open quits the app
- [ ] macOS: start signed in: no sign-in window flashes; type a task title right away, letters appear
- [ ] Themes without kitty: move `~/.cache/kitty/kitty-themes.zip` away (if any), start: the theme list fills, `~/.cache/mstodo-rs/kitty-themes.zip` exists; offline first start says the download failed
- [ ] Token renewal: with `RENEW_BEFORE_SECS` raised locally (not committed), the log shows `refresh, reloading the page` then `new token`

- [ ] List: clicking a row or its checkbox does not open the detail pane; the panel icon next to the star opens it, the open task's row stays highlighted, clicking its icon again closes it
- [ ] List: "Tasks N" is expanded and "Completed N" collapsed on start; headers toggle; a section with no tasks is hidden; Important/Planned show only "Tasks"
- [ ] List: completing a task keeps its row in place for ~1.5 s, then it moves into "Completed" (count updates); in My Day too
- [ ] Sounds: a sound plays after adding a task and after completing one, not when reopening; no sound and no freeze with `canberra-gtk-play` missing from PATH

- [ ] Shortcuts (Ctrl+/ or F1 lists them): none of j k s, Space, Delete, arrows, Enter act while typing in "Add a task", "New list", the task name, a step or the note; Esc in an input returns focus to the list
- [ ] Down/Up and j/k move a ring over the rows, skip a collapsed "Completed" section, stop at the ends, and scroll the row into view in a long list; clicking a row moves the ring there without opening details
- [ ] Enter opens/closes the detail pane of the ringed task (the ring and the open-row highlight can differ); Esc closes the pane, then clears the ring
- [ ] Space completes/reopens the ringed task; Ctrl+I or s toggles important; Ctrl+T toggles My Day; Delete asks first, then the ring moves to a neighbour
- [ ] Ctrl+N focuses "Add a task", Ctrl+L "New list"; Ctrl+1..3 My Day/Important/Planned, Ctrl+4..9 the lists in sidebar order, Ctrl+Up/Down previous/next; Ctrl+R and F5 sync; Ctrl+Q quits
- [ ] Vim keys: gg/G first/last, x done, e renames (pill shows INSERT), dd deletes after the confirm, t My Day; h opens the lists (pill LISTS, drawer in a narrow window), j/k there change the list, l returns
- [ ] `:` / `/` / Ctrl+K open the palette; D, r, R open it filtered to due, remind, repeat; Enter runs the item, Esc clears the query then closes
- [ ] Update check: with a newer GitHub release the status bar shows ⬆ vX.Y.Z and its click opens the .dmg / .zip (Linux: the release page); Settings › Updates "Never check" stops the request
- [ ] Right after start, with nothing clicked, the shortcuts already work (root holds focus); after clicking an empty area of the window they still do
- [ ] `mstodo --new-todo` and `--toggle` still work

- [ ] Layout, wide (≥ 1040 px wide): sidebar, list and detail pane side by side; the detail pane's X and Esc close it
- [ ] Layout, medium (640 to 1039 px, e.g. half of a 1920 screen): sidebar and list; opening a task's details replaces the list, "Back" and Esc return to it with the same ring
- [ ] Layout, narrow (< 640 px, portrait or a 360 px window): no sidebar; the panel button at the top left and Ctrl+B open the lists as a drawer over a dark scrim; picking a list, clicking the scrim or Esc closes it; details fill the window with "Back"; the status line (Synced/errors, sync button) sits under the list; nothing overflows sideways, task text wraps
- [ ] Resize across 640 and 1040 px with details open: no crash, the open task stays open
- [ ] Settings (gear at the top right, or Ctrl+,): Theme, Default list (restart opens on it; delete that list and restart: My Day), Font, Text size, Opacity; each change applies at once and is still there after a restart (`~/.config/mstodo-rs/ui.toml`, mode 600)
- [ ] Theme: "Follow the system" tracks the GNOME dark/light switch; Light and Dark ignore it; the list holds every kitty theme marked (light)/(dark) and typing filters it; try a light kitty theme (e.g. a Solarized Light), a dark one (e.g. Dracula) and a low-contrast one (e.g. a Gruvbox or Nord): text, row meta text ("Note", "Due …"), sidebar, inputs, the date picker, menus, dialogs and the error line are readable in each
- [ ] Theme without kitty themes (`mv ~/.cache/kitty/kitty-themes.zip /tmp/` then restart): the dialog says to run `kitten themes`; put it back afterwards
- [ ] Theme file: copy a gpui-component theme JSON into `~/.config/mstodo-rs/themes/`, restart: it shows under Theme; a broken JSON file is skipped with a warning in the log
- [ ] Font: pick another family (search works), then "Theme default"; Text size 13 and 20: the whole UI scales, rows and dialogs still fit at 360 px
- [ ] Opacity 80% and 60%: click another window: mstodo turns see-through, text stays sharp enough and readable over a white and over a dark wallpaper or window; click back: fully opaque at once. "Off" keeps it opaque
- [ ] Edit `ui.toml` into nonsense, restart: defaults, the file is untouched; change a setting: the broken file is kept as `ui.toml.invalid`
- [ ] Empty states: an empty list says "No tasks in <list>" with the Ctrl+N hint; first start without a snapshot shows "Loading your lists…", and with the sign-in page failing "Couldn't load your tasks" plus "Try again"
- [ ] Titles: add `ux: a`, `fix: b`, `chore: c`, `zzz: d`, `cek server 192.0.2.10 #ops @budi`, `123456 tiket n8n`, `see https://example.com/x and ~/Dev/a.rs`, ``run `cargo test` wip urgent``: the prefix is a tinted pill without the colon (ux magenta, fix red, chore grey, zzz some stable color), `cek ...` has no pill; #tag/@name in the accent color, 123456 in mono yellow (n8n plain), the IP, URL and path in mono cyan, code on a faint background, urgent red, wip amber; the stored title is unchanged (open the details: plain text with `ux:`)
- [ ] Titles, themes: with a light kitty theme (a Solarized Light), a dark one (Dracula) and a low-contrast one, the pill text and every token are readable on the normal, hovered and selected row, also on a completed row (all grey, struck through, still mono where it was)
- [ ] Titles, clicks: clicking the URL opens the browser and does not move the ring to that row; clicking a pill filters the view to that prefix (chip "ux:" under the header, section counts and Down/Up follow the filtered rows); the chip's X, Esc (with no details open) and picking another list clear it; `f` on the ringed row filters by its prefix and does nothing without one
- [ ] Titles, filter edge: with a filter on, completing or renaming the last matching task shows "No “ux:” tasks in …" and the chip still clears it
- [ ] Icon buttons show a tooltip on hover (star, details, sync, settings, lists, back, delete), and Tab reaches them with a visible focus ring
- [ ] Window size is remembered: resize `mstodo`, close it, start it again: same size (check `~/.local/state/mstodo-rs/window.toml`)
- [ ] Maximize, quit with Ctrl+Q, start again: opens maximized; un-maximize goes back to the size before
- [ ] Resize and quit within a second (Ctrl+Q): the last size is kept
- [ ] Narrow (portrait) size is remembered too and opens in the narrow layout
- [ ] Type in a task's note, press Esc: reopen the task, the note is there (also: close button, Back, open another task, switch list)
- [ ] Edit a task's title without Enter, click elsewhere: the title is saved
- [ ] Break the network, press Sync: status and a notification say what failed; lists keep their tasks (no "No tasks in ..." for a list that has some)
- [ ] A failed save (network off) shows a notification and the row goes back to its old value
- [ ] Overdue task: "Overdue · Due ..." is red and readable in a dark, a light and a low-contrast kitty theme
- [ ] Meta line (Due, Repeats, Note) readable in a few kitty themes (e.g. Dracula, Solarized Light, a pastel one)
- [ ] Custom lists show a list icon (not three bars); the sidebar has no "To Do" heading
- [ ] With Orca (or another AT-SPI screen reader): row checkbox, star and details button are announced with the task title
- [ ] Sidebar: even spacing, a rule between the smart lists, the service's lists (Tasks, Assigned to Me, Flagged Emails) and your own lists; in the narrow drawer too
- [ ] Drag one of your lists onto another: it moves there, and stays after Ctrl+R and after a restart; the web app shows the same order
- [ ] Right-click one of your lists: Move up / Move down / Delete list (first has no Move up, last no Move down); Delete asks first
- [ ] Right-click Tasks, Assigned to Me, Flagged Emails, My Day: no menu, and they cannot be dragged
- [ ] About button (i) left of Settings in the title bar opens the About dialog: name, version, description, Microsoft disclaimer, themes credit, license; Esc closes it
