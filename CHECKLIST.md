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
