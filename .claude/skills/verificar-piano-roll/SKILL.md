---
name: verificar-piano-roll
description: "Checks the Piano Roll window in the running app: its toolbar, tools and letters, drawing, resizing and erasing notes, velocity, ghost notes and patterns that are not placed. Use after changing the Piano Roll, its keys, its theme elements or the window that holds it, and before their pull request."
---

What the window should do is in [`docs/spec/ui-pattern-workspace.md`](../../../docs/spec/ui-pattern-workspace.md)
and [`docs/spec/ui-clip-editor.md`](../../../docs/spec/ui-clip-editor.md).

## Covers

`crates/ui/src/detail/piano_roll.rs`, `crates/ui/src/detail/piano_roll/**`,
`crates/ui/src/detail/piano_roll_*.rs` and the `piano-*` rules of the default theme.

## Set up (Linux without a screen)

1. Set up the app as in [`verificar-patterns`](../verificar-patterns/SKILL.md), then size the window
   to 1440x900, focus it and press F7.
2. To check that notes sound without a sound card, point `ALSA_CONFIG_PATH` also at a file whose
   default device is `type file` with `slave.pcm null`, `format raw` and `file "|<reader>"`, where
   `<reader>` reads standard input no faster than the audio plays and counts the bytes that are not
   zero. Never write the output to a plain file: the null device takes it as fast as it can be
   written, and the file fills the disk.

## Steps

1. F4, F7 → the window names a pattern that is nowhere in the Playlist and shows an empty grid.
2. Left click an empty spot → a note fills its row, in the pattern's color; its name shows only
   when the row is high enough. The other channels' notes are behind it, faded.
3. Drag the note's right edge → it stretches; the next note drawn takes that length. One Ctrl+Z
   takes the stretch back.
4. Hold the right button and drag across notes → they go; one Ctrl+Z brings all of them back.
5. Alt+wheel over a note → its velocity changes and the lane follows; one Ctrl+Z after the turn.
6. Ctrl+drag over the grid → the notes under the rectangle are selected.
7. P, B, D, T, C, E and Z → the toolbar lights Draw, Paint, Delete, Mute, Slice, Select and Zoom.
8. Space in Pattern mode → the drawn notes are heard (the reader of step 2 of the set up counts
   bytes that are not zero).
9. Maximize the window → the grid, the velocity lane and the space past the pattern's end are
   shaded as parts of the same window.

## Edge cases

- While the computer keyboard plays notes, the letters play and choose no tool.
- A double right click on a faint note of another channel opens that channel.

## Evidence

A screenshot of steps 2, 6 and 9, and the result of
`cargo test -p renandaw-ui --test main piano_roll`.

## Limits

The file device proves that sound comes out, not how it sounds. The demo's drum samplers are
silent: their saved states have a header the sampler no longer reads; use a synth channel. The
double right click on a faint note was checked by test only.
