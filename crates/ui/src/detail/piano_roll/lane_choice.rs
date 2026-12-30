// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Piano Roll window's lane chooser, beside the lane under the grid: which of a note's values
//! the lane shows.

use egui::{Align2, Id, Rect, Stroke, Ui, pos2, vec2};
use renandaw_engine::model::ExpressionKind;

use super::expression::Lane;
use super::state::PianoRollState;
use crate::kit::element;
use crate::kit::{theme, widgets};

/// The lanes offered, velocity first.
const OFFERED: [Lane; 4] = [Lane::Velocity, Lane::Release, Lane::Slide, Lane::Pressure];

/// Draws the chooser at the top of the column left of `lanes`, the room of every lane under the grid, from
/// `left`.
pub(super) fn lane_choice(ui: &mut Ui, left: f32, lanes: Rect, state: &mut PianoRollState) {
    let column = Rect::from_min_max(pos2(left, lanes.top()), pos2(lanes.left(), lanes.bottom()));
    let shown: Vec<Lane> = if state.expression.is_some() {
        Lane::ALL.iter().zip(state.mpe.lanes).filter_map(|(lane, on)| on.then_some(*lane)).collect()
    } else {
        vec![Lane::Velocity]
    };
    let name = match shown.as_slice() {
        [one] => one.name(),
        _ => "Lanes",
    };
    // As wide as its word, so the lane's scale keeps the column's right side.
    let font = theme::ui_font(theme::TEXT_SMALL);
    let word = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), egui::Color32::PLACEHOLDER).size().x;
    let width = (word + 19.0).min(column.width() - 4.0);
    let at = Rect::from_min_size(column.min + vec2(2.0, 3.0), vec2(width, 20.0));
    if !at.is_positive() || at.bottom() > lanes.bottom() {
        return;
    }
    let label = format!("Lane: {name}");
    let response = widgets::button_area(ui, at, Id::unique("piano-roll-lane-choice"), &label);
    let button = element::BUTTON.attribute("kind", "window-tool").response(&response).enter();
    let ink = widgets::hover_face(ui, ui.painter(), at, &button, &response, false, 6.0);
    let words = at.with_min_x(at.left() + 4.0).with_max_x(at.right() - 13.0);
    widgets::text_in(ui.painter(), words, Align2::LEFT_CENTER, name, font, ink);
    let tip = pos2(at.right() - 7.0, at.center().y);
    ui.painter().add(egui::Shape::line(
        vec![tip + vec2(-3.0, -1.5), tip + vec2(0.0, 1.5), tip + vec2(3.0, -1.5)],
        Stroke::new(1.2, ink),
    ));
    egui::Popup::menu(&response).show(|ui| {
        for lane in OFFERED {
            let spoken = format!("Show {} lane", lane.name());
            let item = crate::kit::menu::Entry::new(lane.name()).chosen(shown == [lane]).named(&spoken).compact();
            if item.show(ui).clicked() {
                if lane == Lane::Velocity {
                    state.expression = None;
                } else {
                    state.expression = Some(ExpressionKind::Pitch);
                    state.mpe.lanes = Lane::ALL.map(|l| l == lane);
                }
                ui.close();
            }
        }
    });
}
