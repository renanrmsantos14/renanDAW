// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Mixer view: the Launcher's strips at full height, and beside them the effects of the
//! selected track in the order the sound passes through them. Everything it does is a command.

use egui::{Align2, Color32, Sense, Stroke, vec2};
use renandaw_engine::model::TrackId;

use super::*;
use crate::interaction::grid::{StripDevice, TrackGrid};
use crate::kit::controls;
use crate::kit::element::{accent_ink, caption_ink, hint_ink, name_ink};

const SIDE: f32 = 280.0;
const ROW: f32 = 30.0;
const ICON: f32 = 24.0;
const PAD: f32 = 10.0;

/// The strips' part of the view and the effects' beside it. A narrow window keeps the strips.
pub(super) fn split(area: Rect) -> (Rect, Rect) {
    let side = SIDE.min(area.width() * 0.4);
    let x = area.right() - side;
    (
        Rect::from_min_max(area.min, Pos2::new(x - 1.0, area.bottom())),
        Rect::from_min_max(Pos2::new(x, area.top()), area.max),
    )
}

#[derive(Clone, Copy)]
enum Icon {
    Up,
    Down,
    Remove,
}

/// A small painted button; `name` is what a screen reader and the tooltip say.
fn icon(ui: &mut Ui, rect: Rect, kind: Icon, name: String, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, Id::unique(("mixer-effect", &name)), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    let ink = match (enabled, response.hovered() || response.has_focus()) {
        (false, _) => hint_ink().gamma_multiply(0.4),
        (true, true) => accent_ink(),
        (true, false) => caption_ink(),
    };
    let (c, r) = (rect.center(), 3.5);
    let stroke = Stroke::new(1.5, ink);
    let painter = ui.painter();
    match kind {
        Icon::Up | Icon::Down => {
            let y = if matches!(kind, Icon::Up) { r / 2.0 } else { -r / 2.0 };
            painter.line_segment([c + vec2(-r, y), c + vec2(0.0, -y)], stroke);
            painter.line_segment([c + vec2(0.0, -y), c + vec2(r, y)], stroke);
        }
        Icon::Remove => {
            painter.line_segment([c + vec2(-r, -r), c + vec2(r, r)], stroke);
            painter.line_segment([c + vec2(-r, r), c + vec2(r, -r)], stroke);
        }
    }
    response.on_hover_text(name).clicked()
}

impl App {
    /// The effects of the selected track, or of Main while no track is selected.
    pub(super) fn mixer_effects(&mut self, ui: &mut Ui, area: Rect, grid: &TrackGrid, actions: &mut Vec<Action>) {
        let column = self.view.selected.and_then(|t| grid.columns.iter().find(|c| c.track == t));
        let (track, name, devices) = match column {
            Some(column) => (column.track, column.name.as_str(), &column.devices),
            None => (TrackId::MAIN, "Main", &grid.main_devices),
        };
        ui.painter().rect_filled(area, 0.0, crate::kit::element::MIXER.look().background());
        let inside = area.shrink(PAD);
        let mut picked = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            ui.set_clip_rect(area.intersect(ui.clip_rect()));
            controls::heading(ui, &format!("Effects of {name}"));
            ui.add_space(4.0);
            if controls::button(ui, "Add effect").clicked() {
                self.open_quick_add_for(Some(track), true);
            }
            ui.add_space(6.0);
            if devices.is_empty() {
                controls::note(ui, "Nothing on this track yet.");
                return;
            }
            egui::ScrollArea::vertical().id_salt(("mixer-effects", track.0)).show(ui, |ui| {
                for (row, device) in devices.iter().enumerate() {
                    let before = row.checked_sub(1).map(|r| devices[r].at);
                    let after = devices.get(row + 1).map(|d| d.at + 1);
                    if effect_row(ui, track, row, device, (before, after), actions) {
                        picked = Some((device.at, device.plugin));
                    }
                }
            });
        });
        if let Some((index, plugin)) = picked {
            self.pick_device(track, detail_view::DeviceAt::at(index), false, false);
            if plugin {
                actions.push(Action::new("device.openEditor", json!({ "track": track.0, "device": index })));
            }
        }
    }
}

/// One effect: its switch, its name (a click opens it), and its place in the chain. True when
/// its name was clicked. `places` are where moving it up and down puts it, as `device.move` counts.
fn effect_row(
    ui: &mut Ui,
    track: TrackId,
    row: usize,
    device: &StripDevice,
    places: (Option<usize>, Option<usize>),
    actions: &mut Vec<Action>,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let at = |right: f32| Rect::from_center_size(Pos2::new(rect.right() - right, rect.center().y), Vec2::splat(ICON));
    // Two of the same effect are told apart by their place.
    let called = format!("{} {}", row + 1, device.name);
    let with = |key: &str, value: Value| {
        let mut params = json!({ "track": track.0, "device": device.at });
        params[key] = value;
        params
    };

    let switch = Rect::from_center_size(Pos2::new(rect.left() + ICON / 2.0, rect.center().y), Vec2::splat(ICON));
    let response = ui.interact(switch, Id::unique(("mixer-effect-on", track.0, device.at)), Sense::click());
    let says = format!("Turn {called} {}", if device.enabled { "off" } else { "on" });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, device.enabled, &says));
    let ink = if response.hovered() || response.has_focus() { accent_ink() } else { caption_ink() };
    if device.enabled {
        ui.painter().circle_filled(switch.center(), 5.0, accent_ink());
    } else {
        ui.painter().circle_stroke(switch.center(), 4.5, Stroke::new(1.5, ink));
    }
    if response.on_hover_text(says).clicked() {
        actions.push(Action::new("device.setEnabled", with("enabled", json!(!device.enabled))));
    }

    let name = Rect::from_min_max(
        Pos2::new(switch.right() + 4.0, rect.top()),
        Pos2::new(at(3.0 * ICON - 12.0).left() - 4.0, rect.bottom()),
    );
    let response = ui.interact(name, Id::unique(("mixer-effect-name", track.0, device.at)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Open {called}")));
    let ink: Color32 = match (device.enabled, response.hovered() || response.has_focus()) {
        (_, true) => accent_ink(),
        (true, false) => name_ink(),
        (false, false) => hint_ink(),
    };
    widgets::text_in(ui.painter(), name, Align2::LEFT_CENTER, &device.name, theme::ui_font(theme::TEXT), ink);
    let open = response.on_hover_text(&device.name).clicked();

    if icon(ui, at(2.0 * ICON + 12.0), Icon::Up, format!("Move {called} up"), places.0.is_some())
        && let Some(to) = places.0
    {
        actions.push(Action::new("device.move", with("to", json!(to))));
    }
    if icon(ui, at(ICON + 12.0), Icon::Down, format!("Move {called} down"), places.1.is_some())
        && let Some(to) = places.1
    {
        actions.push(Action::new("device.move", with("to", json!(to))));
    }
    if icon(ui, at(12.0), Icon::Remove, format!("Remove {called}"), true) {
        actions.push(Action::new("device.remove", json!({ "track": track.0, "device": device.at })));
    }
    open
}
