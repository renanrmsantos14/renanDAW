// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Mixer view: the strips at full height (`session::session_view`), and beside them the
//! effects of the selected strip in the order the sound passes through them. Everything it does
//! is a command.

use egui::{Align2, Color32, Sense, Stroke, StrokeKind, vec2};
use renandaw_engine::model::TrackId;

use super::*;
use crate::interaction::grid::{StripDevice, TrackGrid};
use crate::interaction::{commands, drop};
use crate::kit::controls;
use crate::kit::element::{Selected, accent_ink, caption_ink, hint_ink, name_ink};

const SIDE: f32 = 248.0;
const ROW: f32 = 34.0;
const ICON: f32 = 24.0;
const PAD: f32 = 10.0;
const GAP: f32 = 6.0;

/// The strips' part of the view and the effects' beside it. A narrow window keeps the strips.
pub(super) fn split(area: Rect) -> (Rect, Rect) {
    let side = SIDE.min(area.width() * 0.4);
    let x = area.right() - side;
    (Rect::from_min_max(area.min, Pos2::new(x, area.bottom())), Rect::from_min_max(Pos2::new(x, area.top()), area.max))
}

impl App {
    /// The effects of the selected strip, or of Main while no track is selected.
    pub(super) fn mixer_effects(&mut self, ui: &mut Ui, area: Rect, grid: &TrackGrid, actions: &mut Vec<Action>) {
        let column = self.view.selected.and_then(|t| grid.columns.iter().find(|c| c.track == t));
        let (track, name, devices) = match column {
            Some(column) => (column.track, column.name.as_str(), &column.devices),
            None => (TrackId::MAIN, "Main", &grid.main_devices),
        };
        let background = crate::kit::element::MIXER.look().background();
        ui.painter().rect_filled(area, 0.0, background);
        let card = Rect::from_min_max(area.min + vec2(0.0, GAP), area.max - vec2(GAP, GAP));
        if !card.is_positive() {
            return;
        }
        let el = crate::kit::element::MIXER.id("effects").attribute("kind", "panel").enter();
        let radius = el.radius_or(8.0);
        ui.painter().rect_filled(card, radius, el.background_or(background));
        ui.painter().rect_stroke(card, radius, Stroke::new(1.0, el.border()), StrokeKind::Inside);
        let inside = card.shrink(PAD);
        let mut picked = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            ui.set_clip_rect(card.intersect(ui.clip_rect()));
            let (title, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
            widgets::text_in(ui.painter(), title, Align2::LEFT_CENTER, name, theme::ui_font(theme::TEXT), name_ink());
            controls::note(ui, "Effects");
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt(("mixer-effects", track.0)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if devices.is_empty() {
                    controls::note(ui, "Nothing on this track yet.");
                    ui.add_space(4.0);
                }
                let mut slots = Vec::new();
                for (row, device) in devices.iter().enumerate() {
                    let before = row.checked_sub(1).map(|r| devices[r].at);
                    let after = devices.get(row + 1).map(|d| d.at + 1);
                    let (rect, open) = effect_row(ui, track, row, device, (before, after), actions);
                    slots.push((device.at, rect));
                    if open {
                        picked = Some((device.at, device.plugin));
                    }
                }
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Center), |ui| {
                    if controls::button(ui, "Add effect").clicked() {
                        self.open_quick_add_for(Some(track), true);
                    }
                });
                carried_line(ui, track, card, slots);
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

/// The device being carried: its track and its index.
fn carried(ui: &Ui) -> Option<(TrackId, usize)> {
    ui.data(|d| d.get_temp(Id::unique(drop::DEVICE_CARRYING)))
}

/// While one of `track`'s devices is carried over the rows: a line where it would go. The rows'
/// places are noted for the drop (`device.move`).
fn carried_line(ui: &Ui, track: TrackId, area: Rect, slots: Vec<(usize, Rect)>) {
    let clip = area.intersect(ui.clip_rect());
    if let Some((_, from)) = carried(ui).filter(|(t, _)| *t == track)
        && let Some(pointer) = ui.ctx().pointer_latest_pos().filter(|p| clip.contains(*p))
        && let Some(to) = drop::device_slot_at(&slots, pointer.y, true)
        && to != from
        && to != from + 1
    {
        let y = slots
            .iter()
            .find(|(i, _)| *i == to)
            .map_or_else(|| slots.last().map_or(area.top(), |(_, r)| r.bottom()), |(_, r)| r.top());
        let color = crate::kit::element::DROP_TARGET.attribute("kind", "insert").look().color();
        ui.painter().hline(area.x_range().shrink(PAD), y, Stroke::new(2.0, color));
    }
    if !slots.is_empty() {
        let pass = ui.ctx().cumulative_pass_nr();
        drop::note_device_slots(
            ui.ctx(),
            drop::DeviceSlots { track, area: clip, slots, vertical: true, pass, host_floor: None },
        );
    }
}

/// One effect: its on/off light, its name (a click opens it, a drag moves it, a right-click
/// offers moving and removing it), its dry/wet where it has one and a cross that removes it,
/// drawn while the row is pointed at. Returns the row's place and
/// whether it is to be opened. `places` are where moving it up and down puts it, as `device.move`
/// counts.
fn effect_row(
    ui: &mut Ui,
    track: TrackId,
    row: usize,
    device: &StripDevice,
    places: (Option<usize>, Option<usize>),
    actions: &mut Vec<Action>,
) -> (Rect, bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    // Two of the same effect are told apart by their place.
    let called = format!("{} {}", row + 1, device.name);
    let with = |key: &str, value: Value| {
        let mut params = json!({ "track": track.0, "device": device.at });
        params[key] = value;
        params
    };

    let switch = Rect::from_center_size(Pos2::new(rect.left() + ICON / 2.0, rect.center().y), Vec2::splat(ICON));
    let cross = Rect::from_center_size(Pos2::new(rect.right() - ICON / 2.0, rect.center().y), Vec2::splat(ICON));
    let mix = device
        .mix
        .map(|value| (value, Rect::from_center_size(cross.center() - vec2(ICON + 2.0, 0.0), Vec2::splat(ICON))));
    let name = Rect::from_min_max(
        Pos2::new(switch.right() + 4.0, rect.top()),
        Pos2::new(mix.map_or(cross.left(), |(_, knob)| knob.left()) - 4.0, rect.bottom()),
    );

    let opened = ui.interact(name, Id::unique(("mixer-effect-name", track.0, device.at)), Sense::click_and_drag());
    opened.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Open {called}")));
    let el = crate::kit::element::MIXER
        .id("effect")
        .attribute("kind", "effect")
        .attr(Selected, opened.hovered() || opened.has_focus())
        .enter();
    ui.painter().rect_filled(rect, el.radius_or(6.0), el.background_or(Color32::TRANSPARENT));
    std::mem::drop(el);
    if opened.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if opened.drag_started_by(egui::PointerButton::Primary) {
        drop::start_device_carry(ui.ctx(), track, device.at);
    }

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

    let ink: Color32 = match (device.enabled, opened.hovered() || opened.has_focus()) {
        (_, true) => accent_ink(),
        (true, false) => name_ink(),
        (false, false) => hint_ink(),
    };
    widgets::text_in(ui.painter(), name, Align2::LEFT_CENTER, &device.name, theme::ui_font(theme::TEXT), ink);
    if let Some((value, knob)) = mix {
        mix_knob(ui, knob, track, device.at, value, &called, actions);
    }
    remove_cross(ui, rect, cross, track, device.at, &called, actions);

    let open = opened.clicked();
    // The whole name on hover, only where the row cuts it: a tooltip would cover the row below.
    let cut = widgets::text_width(ui, &device.name, theme::ui_font(theme::TEXT)) > name.width();
    let opened = if cut { opened.on_hover_text(&device.name) } else { opened };
    let mut open_from_menu = false;
    opened.context_menu(|ui| {
        if crate::kit::menu::entry(ui, "Open", None, true).clicked() {
            open_from_menu = true;
            ui.close();
        }
        if crate::kit::menu::entry(ui, "Move up", None, places.0.is_some()).clicked()
            && let Some(to) = places.0
        {
            actions.push(Action::new("device.move", with("to", json!(to))));
            ui.close();
        }
        if crate::kit::menu::entry(ui, "Move down", None, places.1.is_some()).clicked()
            && let Some(to) = places.1
        {
            actions.push(Action::new("device.move", with("to", json!(to))));
            ui.close();
        }
        crate::kit::menu::separator(ui);
        if crate::kit::menu::entry(ui, "Remove", None, true).clicked() {
            actions.push(Action::new("device.remove", json!({ "track": track.0, "device": device.at })));
            ui.close();
        }
    });
    (rect, open || open_from_menu)
}

/// The cross at the end of an effect's row: `device.remove`. It is always there to be clicked or
/// tabbed to, and drawn while the row is pointed at or it has the keys.
fn remove_cross(ui: &Ui, row: Rect, cross: Rect, track: TrackId, at: usize, called: &str, actions: &mut Vec<Action>) {
    let response = ui.interact(cross, Id::unique(("mixer-effect-remove", track.0, at)), Sense::click());
    let says = format!("Remove {called}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &says));
    let lit = response.hovered() || response.has_focus();
    // Not while a device is carried: the rows under it are places to drop on.
    if carried(ui).is_none() && (lit || ui.rect_contains_pointer(row)) {
        let ink = if lit { accent_ink() } else { caption_ink() };
        for half in [vec2(3.5, 3.5), vec2(3.5, -3.5)] {
            ui.painter().line_segment([cross.center() - half, cross.center() + half], Stroke::new(1.5, ink));
        }
    }
    if response.on_hover_text(says).clicked() {
        actions.push(Action::new("device.remove", json!({ "track": track.0, "device": at })));
    }
}

/// The dry/wet knob: a drag, the wheel or a typed number set it (`device.setParam`, one undo a
/// drag), a double-click puts it back.
fn mix_knob(
    ui: &Ui,
    rect: Rect,
    track: TrackId,
    at: usize,
    (value, default): (f64, f64),
    called: &str,
    actions: &mut Vec<Action>,
) {
    let id = Id::unique(("mixer-effect-mix", track.0, at));
    let shown = format!("{:.0}%", value * 100.0);
    let response = widgets::value_area(ui, rect, id, format!("{called} mix"), shown.clone());
    let mut preview = ui.data(|d| d.get_temp::<f64>(id));
    // The knob works in percent, so a typed number reads as the percent it shows.
    let drag = widgets::drag_value_axis(
        ui,
        &response,
        &mut preview,
        value * 100.0,
        0.5,
        2.0,
        (0.0, 100.0),
        default * 100.0,
        widgets::DragAxis::Vertical,
    );
    // A drag's values are one undo step; a typed or reset value is sent as it is.
    let send = |percent: f64, dragged: bool| {
        let mut params = json!({ "track": track.0, "device": at, "param": "mix", "value": percent / 100.0 });
        if dragged {
            params["gesture"] = commands::gesture(format_args!("param:{}:{at}:mix", track.0));
        }
        Action::new("device.setParam", params)
    };
    let position = match drag {
        widgets::Drag::Moving(v) => {
            ui.data_mut(|d| d.insert_temp(id, v));
            actions.push(send(v, true));
            v / 100.0
        }
        widgets::Drag::Done(v) => {
            ui.data_mut(|d| d.remove::<f64>(id));
            actions.push(send(v, true));
            v / 100.0
        }
        widgets::Drag::Set(v) => {
            ui.data_mut(|d| d.remove::<f64>(id));
            actions.push(send(v, false));
            v / 100.0
        }
        widgets::Drag::None => {
            if !response.dragged() {
                ui.data_mut(|d| d.remove::<f64>(id));
            }
            value
        }
    };
    widgets::knob(ui.painter(), rect.center(), theme::KNOB, position as f32, accent_ink(), Some(&response));
    response.on_hover_text(format!("Mix {shown}"));
}
