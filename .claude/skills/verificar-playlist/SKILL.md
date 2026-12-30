---
name: verificar-playlist
description: "Checks the Playlist window of the pattern workspace in the running app: its title row of tools, the placing gestures (draw, paint, mute, slip, slice, select, erase), rows, zoom, snap and the blocks lit while the song plays. Use after changing the Playlist, its commands or its theme element, and before their pull request."
---

What the screens should do is in [`docs/spec/ui-pattern-workspace.md`](../../../docs/spec/ui-pattern-workspace.md).

## Covers

`crates/ui/src/app/playlist.rs`, `crates/ui/src/app/playlist/`, the `pattern.*` commands that move
placed patterns and `lane.rename` in `crates/session/src/commands/`, and the `playlist-clip`
element of `crates/theme-package`.

## Set up (Linux without a screen)

As in [`verificar-patterns`](../verificar-patterns/SKILL.md), on a display of your own, with
`demo/demo.renandaw`. The Playlist opens maximized; the button at the right of its title row makes it
float and back. With the null audio device the song runs much faster than real time.

## Steps

1. Look at the title row → name, tools, Snap, zoom and the window buttons on one line, the ruler
   right under it.
2. Draw on an empty cell → a block of the chosen pattern; Ctrl+Z → it goes.
3. Mute tool on a block → it dims.
4. Slice with Alt held, inside a block → two blocks; at Snap Bar, a one-bar block is cut too.
5. Slip tool, drag a block sideways → its notes move inside it, at Snap Bar too.
6. Right drag over blocks → they are erased; Ctrl+Z brings them all back at once.
7. Drag a block, then its right edge → it moves (also to another row), then grows; Ctrl+Z undoes
   each gesture alone.
8. Ctrl+wheel → zoom; a drag with Alt held → the block lands off the grid; Ctrl+drag → a selection.
9. Double click a block → the Piano Roll opens on its pattern; double click a row's name → a field
   that renames the row.
10. Narrow the app to 900x700 → the title row stays one line, the tools that do not fit under "...".
11. Song, Space → the block under the playhead is lit; Space again → none is.

## Edge cases

- Ctrl+C with the Playlist in front → a hint says what Delete, Mute and Shift+drag do.
- After closing, `git status` is clean (delete the `.backup` folder the app can leave in `demo`).

## Evidence

Screenshots of steps 1, 4, 5, 10 and 11, and the result of
`cargo test -p renandaw-ui --test main playlist` and `cargo test -p renandaw-session playlist`.

## Limits

Nothing here is heard: whether muted, slipped and cut patterns sound as they look needs a computer
with audio (the commands' and the engine's tests cover the model).
