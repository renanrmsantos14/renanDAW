// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pattern mode: the transport plays one pattern in a loop instead of the Playlist
//! (`docs/spec/ui-pattern-workspace.md` › Pattern mode).
//!
//! The mode is not a second way of playing. The [`Controller`] builds the player's graph from a
//! copy of the project whose arrangement is the pattern alone, looped at its length
//! ([`pattern_project`]), and swaps it in like any edit; the graph says which pattern it plays
//! ([`PatternLoop`]), so the renderer knows to begin it at its start and to keep the playhead in
//! it. Renders and exports build their graphs from the project itself and never see the mode.

use renandaw_model as model;
use renandaw_model::{ArrangementLane, Clip, ContentId, LoopRange, Project};

use crate::{Controller, Renderer};

/// The pattern a graph plays in place of the Playlist.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PatternLoop {
    pub(crate) content: ContentId,
    /// In beats, more than 0.
    pub(crate) length: f64,
}

impl PatternLoop {
    /// `beat` brought inside the pattern, from 0 to before its end.
    fn wrap(self, beat: f64) -> f64 {
        let inside = beat.rem_euclid(self.length);
        // The remainder of a beat just below 0 rounds up to the length itself.
        if inside.is_finite() && inside < self.length { inside } else { 0.0 }
    }
}

/// `project` as Pattern mode plays it: its arrangement is one clip of the pattern `content` from
/// beat 0, repeated by the loop region. What belongs to a place in the song is left out, since
/// the pattern has none there: the tempo and time-signature changes and the arrangement's
/// automation, so the pattern plays at the project's own tempo with every parameter at its own
/// value. Tracks, mixer and devices are the project's. `None` when the project has no such
/// pattern, or one with no length to play. Allocates.
pub(crate) fn pattern_project(project: &Project, content: ContentId) -> Option<(Project, PatternLoop)> {
    let length = project.content(content).filter(|c| c.is_pattern())?.length;
    let range = LoopRange { start: 0.0, end: length };
    if !range.is_valid_region() {
        return None;
    }
    let mut out = project.clone();
    let lane = ArrangementLane { clips: vec![Clip::new(content, 0.0, length)], ..ArrangementLane::default() };
    out.arrangement = model::Arrangement { lanes: vec![lane], ..model::Arrangement::default() };
    out.transport.loop_range = Some(range);
    out.transport.loop_enabled = true;
    out.transport.tempo_changes = model::IdList::new();
    out.transport.time_signature_changes.clear();
    for channel in &mut out.channels {
        channel.automation.clear();
        model::visit_devices_mut(&mut channel.devices, &mut |device| device.automation.clear());
    }
    Some((out, PatternLoop { content, length }))
}

impl Controller {
    /// Makes the graphs built from now on play the pattern `content` in a loop instead of the
    /// arrangement, or the arrangement again (`None`). Takes effect with the next
    /// [`Controller::update`]; a project without that pattern plays its arrangement.
    pub fn set_pattern(&mut self, content: Option<ContentId>) {
        self.updater.pattern = content;
    }

    /// The pattern set by [`Controller::set_pattern`].
    pub fn pattern(&self) -> Option<ContentId> {
        self.updater.pattern
    }
}

impl Renderer {
    /// `beat` where the transport may go: inside the pattern while one plays in place of the
    /// arrangement, as it is otherwise.
    pub(crate) fn beat_in_pattern(&self, beat: f64) -> f64 {
        self.graph.pattern.map_or(beat, |pattern| pattern.wrap(beat))
    }

    /// After a swap from a graph that played `before`: a pattern begins at its start, and the
    /// arrangement goes on from the play start marker it had before the mode. The same pattern,
    /// made shorter, keeps the playhead and the marker inside it. Never allocates.
    pub(crate) fn follow_pattern(&mut self, before: Option<PatternLoop>) {
        let now = self.graph.pattern;
        if now.map(|p| p.content) == before.map(|p| p.content) {
            let Some(pattern) = now.filter(|p| before.is_some_and(|b| p.length < b.length)) else { return };
            let marker = self.beat_in_pattern(self.transport.start_beat);
            let playhead = self.playhead_beat();
            if self.transport.running && playhead >= pattern.length {
                self.set_position(self.beat_in_pattern(playhead));
            } else if !self.transport.running && marker != self.transport.start_beat {
                self.set_position(marker);
            }
            self.transport.start_beat = marker;
            return;
        }
        if before.is_none() {
            self.transport.song_start = self.transport.start_beat;
        }
        self.pending_jump = None;
        self.set_position(if now.is_some() { 0.0 } else { self.transport.song_start });
    }
}

#[cfg(test)]
#[path = "pattern_mode_tests.rs"]
mod tests;
