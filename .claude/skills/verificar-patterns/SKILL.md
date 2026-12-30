---
name: verificar-patterns
description: "Checks the pattern workspace in the running app: its windows (Playlist, Channel Rack, Piano Roll, Mixer), the pattern selector, Pattern/Song playback and the steps. Use after changing the workspace, the pattern bar, the Channel Rack, pattern mode or the default theme, and before their pull request."
---

What the screens should do is in [`docs/spec/ui-pattern-workspace.md`](../../../docs/spec/ui-pattern-workspace.md).

## Covers

`crates/ui/src/app/workspace.rs`, `crates/ui/src/settings/workspace_layout.rs`,
`crates/ui/src/app/pattern_bar.rs`, `crates/ui/src/app/pattern_rack.rs`,
`crates/engine/src/pattern_mode.rs`, `crates/session/src/commands/pattern.rs` and the
`crates/ui/themes/renandaw-graphite` theme.

## Set up (Linux without a screen)

1. `cargo build -p renandaw`; `Xvfb :77 -screen 0 1440x900x24` in the background; keep its PID.
2. For pattern playback without a sound card, a file with `pcm.!default { type null }` and
   `ctl.!default { type null }`, named after the system's own in `ALSA_CONFIG_PATH`
   (`/usr/share/alsa/alsa.conf:<file>`).
3. Open `demo/demo.renandaw` with `--renderer glow --new-instance --no-animations --data-dir <new folder>`.
   There is no window manager: size and focus the window with `xdotool windowsize` and `windowfocus`
   before any key.
4. Move the pointer off the Playlist before a screenshot: under it, the grid shows a faded
   preview of the chosen pattern, which is not a clip.

## Steps

1. Open with a new data folder → the Playlist fills the area right of the browser.
2. F6 → the Channel Rack floats over it, with the pattern's name, color, Steps and Swing.
3. F4 → "Pattern 4" is created and chosen in the selector, the Playlist's list and the rack.
4. F7 → the Piano Roll opens in front, empty; F7 again → it closes.
5. `-` until Beat is chosen → the rack shows Beat's steps.
6. Left click the second Kick step → it lights; right click → it goes off; Ctrl+Z twice → each
   edit is undone on its own.
7. F9 → the Mixer opens over the rack; F5 → the Playlist comes to the front.
8. Ctrl+Shift+H → only the Playlist is left, as in step 1.
9. Open the rack and the Piano Roll, close the app, open it with the same data folder → the
   windows are where they were.
10. L, then Space → Pattern is lit and the Piano Roll's playhead loops within the pattern's one
    bar; Space stops it.
11. F4, then F2 → the name in the selector becomes a field with its text selected.

## Edge cases

- L without an audio device → refused with a message about Audio settings, and Song stays lit.
- After closing, `git status` is clean (the app can leave a `.backup` folder in `demo`: delete it).

## Evidence

A screenshot of steps 1, 2, 6, 7 and 10, and the result of
`cargo test -p renandaw-ui --test main workspace::` (it matches `pattern_workspace::` too).

## Limits

The null device proves the playhead, not the sound: listening needs a computer with audio.
Dragging and resizing a window is covered by `crates/ui/tests/workspace.rs`.
