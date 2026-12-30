# Verification skills

One line per area: skill | paths it covers | what it checks.

- verificar-patterns | crates/ui/src/app/workspace*.rs, crates/ui/src/app/pattern_*.rs, crates/engine/src/pattern_mode.rs, crates/session/src/commands/pattern.rs, crates/ui/themes/renandaw-graphite/** | windows, pattern selector, Pattern/Song, steps
- verificar-playlist | crates/ui/src/app/playlist.rs, crates/ui/src/app/playlist/**, crates/session/src/commands/{pattern,lane}.rs | Playlist title row, tools and gestures, rows, lit blocks
- verificar-piano-roll | crates/ui/src/detail/piano_roll*.rs, crates/ui/src/detail/piano_roll/** | tools and letters, notes, velocity, ghost notes, unplaced patterns
- verificar-mixer | crates/ui/src/app/mixer_view.rs, crates/ui/src/session/session_view/window.rs, crates/ui/src/session/mixer_strip.rs, crates/ui/src/kit/meter.rs, crates/ui/src/kit/mixer_controls.rs | Mixer window: strips, faders, meters, effects panel
