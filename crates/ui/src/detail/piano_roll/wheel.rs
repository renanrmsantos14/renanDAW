// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Alt and the wheel over a note, in the Piano Roll window: the value the lane shows, velocity or
//! release velocity, changes. The steps of one turn are one command, sent when Alt is let go or
//! the pointer leaves the note.

use egui::{Ui, Vec2};
use serde_json::json;

use super::expression::Lane;
use super::layout::{Layout, note_at};
use super::state::PianoRollState;
use super::{Effect, PianoClip};
use crate::kit::widgets::{self, Action};

/// What one step of the wheel changes a velocity by.
const STEP: f64 = 4.0;

/// The turn of the wheel in progress.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WheelEdit {
    index: usize,
    release: bool,
    by: f64,
}

/// What this frame's turn of the wheel shows: the preview of the notes and the value's label.
#[derive(Default)]
pub(super) struct Wheeled {
    pub(super) preview: Option<Effect>,
    pub(super) label: Option<(usize, f64)>,
}

pub(super) fn wheel_value(
    ui: &Ui,
    state: &mut PianoRollState,
    layout: &Layout,
    clip: &PianoClip,
    alt: bool,
    actions: &mut Vec<Action>,
) -> Wheeled {
    let over = widgets::pointer_over(ui, layout.grid)
        .and_then(|pos| note_at(layout, &clip.notes, pos))
        .map(|(index, _)| index)
        .filter(|_| state.in_window && state.gesture.is_none());
    state.hover_note = over;
    if let Some(index) = over.filter(|_| alt) {
        let steps: f64 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta: Vec2 { x, y }, .. } => Some(if *y == 0.0 { *x } else { *y }),
                    _ => None,
                })
                .filter(|step| *step != 0.0)
                .map(|step| f64::from(step.signum()))
                .sum()
        });
        if steps != 0.0 {
            if state.wheel_edit.as_ref().is_none_or(|edit| edit.index != index) {
                commit(state, clip, actions);
                if !state.selected.contains(&index) {
                    state.selected = std::collections::BTreeSet::from([index]);
                }
                let lanes = state.mpe.lanes;
                let shown = |lane: Lane| Lane::ALL.iter().zip(lanes).any(|(l, on)| *l == lane && on);
                let release = state.expression.is_some() && shown(Lane::Release) && !shown(Lane::Velocity);
                state.wheel_edit = Some(WheelEdit { index, release, by: 0.0 });
            }
            if let Some(edit) = state.wheel_edit.as_mut()
                && let Some(note) = clip.notes.get(index)
            {
                let now = value(note, edit.release);
                edit.by = (edit.by + steps * STEP).clamp(1.0 - now, 127.0 - now);
            }
        }
    }
    let Some(edit) = state.wheel_edit.clone() else { return Wheeled::default() };
    let shows = if edit.release {
        Wheeled::default()
    } else {
        Wheeled { preview: Some(Effect::Velocity(edit.by)), label: Some((edit.index, edit.by)) }
    };
    if !alt || over != Some(edit.index) {
        commit(state, clip, actions);
    } else if edit.release
        && let Some(note) = clip.notes.get(edit.index)
    {
        let value = (value(note, true) + edit.by) / 127.0;
        state.mpe.release = Some((state.selected.iter().copied().collect(), value));
    }
    shows
}

/// A note's velocity, or release velocity, from 1 to 127.
fn value(note: &renandaw_engine::model::Note, release: bool) -> f64 {
    if release {
        f64::from((note.release_velocity * 127.0).round())
    } else {
        f64::from(renandaw_session::midi_velocity(note.velocity))
    }
}

/// Sends the turn in progress as its one command.
fn commit(state: &mut PianoRollState, clip: &PianoClip, actions: &mut Vec<Action>) {
    let Some(edit) = state.wheel_edit.take() else { return };
    if edit.release {
        state.mpe.release = None;
    }
    let Some(note) = clip.notes.get(edit.index) else { return };
    if edit.by == 0.0 {
        return;
    }
    let mut params = clip.address.clone();
    params["notes"] = json!(state.selected.iter().collect::<Vec<_>>());
    if edit.release {
        params["velocity"] = json!((value(note, true) + edit.by).clamp(1.0, 127.0));
        actions.push(Action::new("note.setReleaseVelocity", params));
    } else {
        params["by"] = json!(edit.by);
        actions.push(Action::new("note.setVelocity", params));
    }
}
