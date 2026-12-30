---
description: Functional spec of the pattern workspace, planned - the Playlist, Channel Rack, Piano Roll and Mixer as loose windows, their tools, mouse gestures and keys
read_when: pattern workspace, Playlist, Channel Rack, Piano Roll window, Mixer window, loose windows, F5 F6 F7 F9, pattern picker, Pattern or Song mode, paint tool, slip, slice, mute a pattern
type: spec
status: planned
last_verified: 2026-12-29
covers:
  - crates/ui/src/app/workspace.rs
  - crates/ui/src/settings/workspace_layout.rs
  - crates/ui/src/app/playlist.rs
  - crates/ui/src/app/pattern_rack.rs
  - crates/ui/src/app/mixer_view.rs
---

# UI: pattern workspace

Functional spec, written from FL Studio's public online manual ([Sources](#sources)), not from its
files. Workflow and keys follow it; the look is renanDAW's own
([ADR 0009](../decisions/0009-ui-toolkit-and-look.md)). Nothing here is built yet unless *Today*
says so.

*Today:* everything under [Windows](#windows), [Patterns and transport](#patterns-and-transport) and
[Channel Rack](#channel-rack) is built, and so are the keys R (record), F2 and F9 losing their old
meaning, and letters being notes while the computer keyboard plays. Everything under
[Playlist](#playlist) is built too.

## Windows

- Four windows inside the main window: Playlist, Channel Rack, Piano Roll and Mixer. Each moves by
  its title bar, resizes at its edges, comes to the front when clicked and closes with its button.
- A key opens a window, brings it forward if another covers it, and closes it if it is in front:
  F5 Playlist, F6 Channel Rack, F7 Piano Roll, F9 Mixer. The control bar has a button for each,
  lit while its window is open.
- The app starts in the workspace until the Launcher or the Arrangement was the last one shown.
- A new project opens with the Playlist filling the workspace. Position, size and which windows
  are open are kept between sessions; Ctrl+Shift+H puts them back.
- A window never leaves the workspace: a smaller main window moves and shrinks it.
- The Launcher and the Arrangement stay as they are. Tab goes from the workspace to the one of them
  shown last, and a window's key or button comes back.
- Moving or resizing near an edge of the workspace, or of another window, snaps to it. A double
  click on the title bar, or its button, fills the workspace and gives the place back. The window
  that fills the workspace stays behind the others when it is pressed.
- The detail area shows only the track's devices here, closed until asked for: the notes are in the
  Piano Roll. An audio clip's editor is not in the workspace.
- `settings.txt` keeps the layout in one line, `workspace`; a value it cannot read is the first
  layout. Places are kept as the person left them: a smaller main window changes what is drawn, not
  what is kept.

## Patterns and transport

- The control bar has the pattern picker (previous, name, next, new) and a Pattern/Song switch.
  Pattern plays the picked pattern in a loop; Song plays the Playlist.
- Space plays and stops, L switches Pattern and Song, R records, + and - pick the next and the
  previous pattern, F4 makes an empty pattern and F2 renames the picked one.
- F2 (selection color) and F9 (record) lose their old meaning. Both can be set in Settings.
- While the computer keyboard plays notes, single letters are notes, not tools.

## Channel Rack

- One row per track: mute, pan, volume, the name button, then the steps, or a miniature of the
  notes when the pattern holds more than steps can show.
- Left click or drag turns steps on, right click or drag turns them off. A click on the miniature
  opens the Piano Roll on that track. The name button opens its instrument; its right-click menu
  has Piano Roll, rename and color.
- The header has the pattern's length and the swing, which is one for the whole project
  (`transport.setSwing`).
- The steps of one click or drag are one undo step (`pattern.setStep` with `gesture`).

## Piano Roll

- A window of its own: title with a track menu (tracks holding notes are marked), tools, keyboard,
  grid, and a lane below for velocity and the other note properties.
- Draw: left click adds a note as long as the last one touched, a drag moves it, its right edge
  resizes it, right click deletes. Ctrl+drag selects. Alt+wheel over a note changes its velocity, or its release
  velocity while that lane shows alone: of the selected notes when the note is one of them; one turn
  is one undo step, sent when Alt is let go or the pointer leaves the note. With Zoom, a click
  zooms in twice, a drag zooms to the stretch and right click shows the whole length. A faint note
  of another track of the pattern, double-clicked with the right button, opens that track.
- Tools: Draw P, Paint B, Delete D, Mute T, Slice C, Select E, Zoom Z.
- The other tracks' notes of the same pattern show faintly, and the scale is highlighted. Every
  function of today's editor stays.
- The tools sit in the window's title bar; in a narrower window they, and then the other controls,
  move into menus. The lane's chooser sits at its left: velocity, release velocity, slide and
  pressure (a note has no pan).
- A pattern never placed in the Playlist takes every note edit; the loop, crop and split controls,
  which act on a placed clip, are hidden or grayed there.

## Playlist

- Left: the picker, a list of patterns to choose from or drag. In the title bar, on one line with
  the window's name and buttons: tools, snap, zoom and the channel of the pattern being edited;
  what does not fit goes to a menu at the end of the line. The grid starts right under it, with a
  ruler with markers. Rows have a name and a mute switch.
- Draw P: left click on empty space places the picked pattern, a drag moves it, an edge resizes
  it, Shift+drag copies. Paint B repeats it along the drag. Delete D, Mute T, Slip S, Slice C,
  Select E. Right click on a clip deletes it, and a right drag deletes every clip it crosses.
- A double click opens the pattern in the Piano Roll. Ctrl+drag selects; Alt turns snap off
  during a gesture. Ctrl+wheel zooms.
- A clip shows its pattern's name, color and notes. A muted clip is grayed and silent. Muting a
  row mutes its clips.
- While the Song plays, the clips under the playhead light up in their pattern's color (theme
  element `playlist-clip`, state `playing`). Muted clips do not, and nothing changes while the
  transport is stopped.
- The tool letters act while the Playlist has the focus and the computer keyboard is off. A
  double click on a row's name renames it. Escape cancels a gesture or clears the selection.
  Dragging a block's left edge does not reach before the start of a pattern that does not repeat.
  While the Playlist has the focus, P is Draw rather than the key map's plug-in editor, and the
  tool letters cannot be changed in Settings.
- Slip moves by the snap, or by sixteenths when the snap is as long as the pattern. Slice cuts at
  the snap, or at a sixteenth when no snap line lies inside the clip.
- A drag straight up or down changes a clip's row and keeps its start, on the snap or not.

## Mixer

- Main first, then one strip per track, scrolled sideways; the selected strip's effects are in a
  panel at the right.
- Strips fill the window's height: name and color, meter beside the fader with its dB scale and the
  held peak, pan, mute, solo, arm, and a switch for its send to the selected strip's target. The
  meter takes the track's color. Right click on mute solos; a double click on a fader, pan or knob
  puts its default back.
- A send that is on keeps its switch beside its knob, so it can be switched off. Main and group
  strips switch the selected track's output instead.
- Cue and the A/B crossfader have a row of their own; a strip too low for it offers them in its
  right-click menu. Main has the metronome in that place.
- With I/O open in a low window, the audio input block gives way to the fader. A window too short
  for that drops the I/O section, and a row that would lie over a strip's name is left out.
- No send or output switch is offered for a route that would make a loop.
- The effects panel lists the devices in order: on/off light, name (opens it), and a mix knob for
  a device that has a mix parameter. A drag reorders (a line shows where it lands); under the
  pointer a row has a cross that removes it, hidden while a device is carried; a right click offers
  Open, Move up, Move down and Remove; the last row adds one.

## Commands

Every gesture runs an existing command where there is one. These are additions; no existing
command changes its name, its parameters' meaning or its result:

| Command | Does |
|---|---|
| `transport.setPatternMode` | Plays one pattern in a loop in place of the Playlist, or goes back to it |
| `pattern.rename`, `pattern.setLength` | Name and length of a pattern that may be on no row yet |
| `pattern.setEnabled` | Mutes or unmutes placed patterns, by clip, as one undo step |
| `lane.rename` | Renames a row of the Playlist |
| `pattern.placeMany`, `pattern.moveMany`, `pattern.remove` | Places, moves (or copies) and removes several placed patterns as one undo step |
| `pattern.slip` | Moves what a placed pattern plays inside its block |
| `note.*` with `pattern` | The note commands take `pattern` and `track` where they take `clip`, so a pattern on no row can be edited |

All of these exist. Shortening a
pattern keeps the notes past its end, as `clip.setLength` does. A place that plays the whole pattern
follows its new length, growing no further than the next pattern on its row; a place trimmed or
stretched by hand keeps its own.

`pattern.setEnabled` takes `clips`, each `{ "clip": id }` with the place's clip id from
`pattern.list`, and `enabled`; it returns `{ "enabled", "clips": [ids] }`. A place on a row or on a
track's lane can be muted; it keeps its spot and its saved state, and the pattern's other places
still play. A row is muted by passing all its places. `lane.rename` takes `row` (from 0, as
`pattern.place`) and `name`, and returns `{ "row", "lane", "name" }`; naming a row not used yet
makes it, with the rows before it.

`pattern.placeMany` takes `pattern`, `starts` (beats, at most 1024) and optionally `row`, and
returns `{ "row", "clips" }`. `pattern.moveMany` takes `clips`, `beats` and `rows` (both
differences) and optionally `copy`, and returns `{ "clips" }`. `pattern.remove` takes `clips` and
returns `{ "removed" }`. Each does all of it or nothing. `pattern.slip` takes `clip` (an id) and
`offset`, in beats from 0 to below the pattern's length, and returns `{ "clip", "offset" }`.

### Pattern mode

`transport.setPatternMode` takes `on` and, to turn it on, `pattern` (an id from `pattern.list`; the
pattern may be on no row). It is what the transport plays, not part of the project: no undo step,
no unsaved change, nothing in the file.

- The pattern plays from its start and repeats at its own length, on all its tracks, through their
  devices and the mixer. The Playlist and the other patterns are silent. Launching a clip still
  works, and is heard in place of the pattern on that clip's track.
- What belongs to a place in the song does not apply: tempo and time-signature changes and the
  Playlist's automation. The pattern plays at the project's tempo, with each control at its value.
- Turning it on or off neither starts nor stops the transport. On, the playhead goes to the
  pattern's start; off, to the play start marker the Song had. Turning on for another pattern
  switches to it.
- Edits of the pattern are heard while it plays. When an undo takes the pattern away, or another
  open project becomes the active one, the transport is back on the Song.
- Leaving the workspace for a full view puts the transport back on the Song: its switch is only in
  the workspace.
- The Playlist shows no playhead in this mode and its ruler moves nothing. The Piano Roll's playhead
  follows the pattern that plays, and shows nowhere on another pattern's notes.
- `launcher.state` says which with `pattern_mode` and `pattern`. `beat`, `position` and
  `start_beat` are then inside the pattern, from 0 to its length.
- Exports and offline renders are always the Song. The Playlist cannot be recorded in this mode,
  nor the mode turned on while it is recorded.
- A track frozen with a plug-in on it is silent in this mode: its plug-ins rest, and the frozen
  sound is the Song's.

## Not planned here

Audio and automation clips on the Playlist, a wet knob for plug-ins without a mix parameter,
windows outside the main window, a mute state of a row's own.

## Sources

FL Studio Online Manual, read 2026-12-29, under
<https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/>:
`basics_workflow.htm`, `basics_shortcuts.htm`, `playlist.htm`, `channelrack.htm`, `pianoroll.htm`,
`mixer.htm`.
