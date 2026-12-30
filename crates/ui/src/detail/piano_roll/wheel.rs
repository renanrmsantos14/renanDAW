// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Alt and the wheel over a note, in the Piano Roll window: the value the lane shows, velocity or
//! release velocity, changes. The steps of one turn are one command, sent when Alt is let go or
//! the pointer leaves the note.

use egui::{Ui, Vec2};
use serde_json::{Value, json};

use super::expression::Lane;
use super::layout::{Layout, note_at};
use super::state::PianoRollState;
use super::{Effect, PianoClip};
use crate::kit::widgets::{self, Action};

/// What one step of the wheel changes a velocity by.
const STEP: f64 = 4.0;

/// The turn of the wheel in progress. It keeps the address and the notes it began on, so it is
/// sent to them even when the editor has moved on to others.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WheelEdit {
    address: Value,
    notes: Vec<usize>,
    /// The note under the pointer, and its value when the turn began.
    index: usize,
    start: f64,
    release: bool,
    by: f64,
    /// The part of a notch turned and not yet a step: a touchpad or a fine wheel sends many
    /// small turns for one.
    turned: f64,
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
        // With the right button down the wheel steps through the tools.
        .filter(|_| state.in_window && state.gesture.is_none() && !ui.input(|i| i.pointer.secondary_down()));
    state.hover_note = over;
    if let Some(index) = over.filter(|_| alt) {
        let turn: f64 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    // With Ctrl (Cmd) the wheel zooms.
                    egui::Event::MouseWheel { unit, delta: Vec2 { x, y }, modifiers, .. }
                        if !modifiers.command && !modifiers.ctrl =>
                    {
                        Some(notches(*unit, if *y == 0.0 { *x } else { *y }))
                    }
                    _ => None,
                })
                .sum()
        });
        if turn != 0.0 {
            if state.wheel_edit.as_ref().is_none_or(|edit| edit.index != index) {
                actions.extend(state.take_wheel_edit());
                if !state.selected.contains(&index) {
                    state.selected = std::collections::BTreeSet::from([index]);
                }
                let lanes = state.mpe.lanes;
                let shown = |lane: Lane| Lane::ALL.iter().zip(lanes).any(|(l, on)| *l == lane && on);
                let release = state.expression.is_some() && shown(Lane::Release) && !shown(Lane::Velocity);
                let notes = state.selected.iter().copied().collect();
                let start = clip.notes.get(index).map_or(1.0, |note| value(note, release));
                let address = clip.address.clone();
                state.wheel_edit = Some(WheelEdit { address, notes, index, start, release, by: 0.0, turned: 0.0 });
            }
            if let Some(edit) = state.wheel_edit.as_mut() {
                edit.turned += turn;
                let whole = edit.turned.trunc();
                if whole != 0.0 {
                    edit.turned -= whole;
                    // A release velocity of 0 stays there when turned down.
                    edit.by = (edit.by + whole * STEP).clamp((1.0 - edit.start).min(0.0), 127.0 - edit.start);
                }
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
        actions.extend(state.take_wheel_edit());
    } else if edit.release {
        state.mpe.release = Some((edit.notes, (edit.start + edit.by) / 127.0));
    }
    shows
}

/// The notches one wheel event turns: a line is one, and a touchpad's points one every 40.
fn notches(unit: egui::MouseWheelUnit, delta: f32) -> f64 {
    let delta = f64::from(delta);
    match unit {
        egui::MouseWheelUnit::Point => delta / 40.0,
        // macOS reports a slow notch of a mouse wheel as part of a line.
        egui::MouseWheelUnit::Line if cfg!(target_os = "macos") && delta.abs() < 1.0 && delta != 0.0 => delta.signum(),
        egui::MouseWheelUnit::Line => delta,
        egui::MouseWheelUnit::Page if delta != 0.0 => delta.signum(),
        egui::MouseWheelUnit::Page => 0.0,
    }
}

/// A note's velocity, or release velocity, from 1 to 127.
fn value(note: &renandaw_engine::model::Note, release: bool) -> f64 {
    if release {
        f64::from((note.release_velocity * 127.0).round())
    } else {
        f64::from(renandaw_session::midi_velocity(note.velocity))
    }
}

impl PianoRollState {
    /// The turn of the wheel in progress as its one command, when it changed anything.
    pub(crate) fn take_wheel_edit(&mut self) -> Option<Action> {
        let edit = self.wheel_edit.take()?;
        if edit.release {
            self.mpe.release = None;
        }
        if edit.by == 0.0 {
            return None;
        }
        let mut params = edit.address;
        params["notes"] = json!(edit.notes);
        if edit.release {
            params["velocity"] = json!(edit.start + edit.by);
            Some(Action::new("note.setReleaseVelocity", params))
        } else {
            params["by"] = json!(edit.by);
            Some(Action::new("note.setVelocity", params))
        }
    }
}
