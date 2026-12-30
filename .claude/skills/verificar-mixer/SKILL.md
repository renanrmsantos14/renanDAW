---
name: verificar-mixer
description: "Checks the Mixer window of the pattern workspace in the running app: tall strips, faders, pan, mute, solo, sends, live meters and the selected track's effects. Use after changing the Mixer's strips, its effects panel, the level meters or the mixer's theme rules, and before their pull request."
---

What the screen should do is in [`docs/spec/ui-pattern-workspace.md`](../../../docs/spec/ui-pattern-workspace.md) › Mixer.

## Covers

`crates/ui/src/app/mixer_view.rs`, `crates/ui/src/session/session_view/window.rs`,
`crates/ui/src/session/mixer_strip.rs`, `crates/ui/src/kit/meter.rs`,
`crates/ui/src/kit/mixer_controls.rs` and the `mixer[kind=…]` rules of the themes.

## Set up (Linux without a screen)

1. `cargo build -p renandaw`; `Xvfb :93 -screen 0 1440x900x24` in the background; keep its PID.
2. Open `demo/demo.renandaw` with `--renderer glow --new-instance --no-animations --data-dir <new folder>`.
   Size and focus the window with `xdotool windowsize` and `windowfocus`.
3. For live meters, a PulseAudio null sink (`pulseaudio`, `libasound2-plugins`) with a file whose
   `pcm.!default` is `type pulse`, named after the system's own in `ALSA_CONFIG_PATH`.
4. An instant `xdotool click` can be missed: `mousemove`, wait, `mousedown`, wait, `mouseup`.

## Steps

1. F9, then the window's maximize square → the strips use the whole height, each with its color
   on top; the selected strip's effects are at the right.
2. Drag a fader and a pan, double click each → they move, then go back to the default.
3. Click Mute, then Solo; Ctrl+Z after each → one undo per gesture.
4. Select a strip, add an effect from the panel, switch it off and on, drag it above another,
   remove it with the cross → one undo per step.
5. In Song mode press Space → the meters move and keep the held peak; Bassline sounds from bar 2,
   in its track's color. Stop → no continuous repaint.
6. Resize to 900×700 → the strips scroll sideways and the effects panel stays.
7. Resize to 1440×400 → right click a strip: Cue on the headphones and Crossfader A/B/off.

## Edge cases

- The demo's drum samplers are silent: their saved state has an older header.
- After closing, `git status` is clean (the app can leave a `.backup` folder in `demo`: delete it).

## Evidence

A screenshot of steps 1, 6 and 7, two of step 5 at different positions, and the result of
`cargo test -p renandaw-ui --test main mixer_view::`.

## Limits

The null sink proves the meters read the engine, not the sound. Right click to solo on Mute, the
sends, the dry/wet knob and I/O in a low window are covered by `crates/ui/tests/mixer_view.rs`.
