// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Beside and over the grid: the picker, the patterns to choose from or drag in, and the toolbar
//! with the tools, the snap, the zoom and the channel of the pattern being edited.

use egui::{Align2, Color32, Id, Ui};

use super::gesture::Gesture;
use super::*;
use crate::interaction::toolbar::IconButton;
use crate::kit::{menu, theme, widgets};

const ITEM: f32 = 46.0;
const TOOL: f32 = 28.0;
const LINE: f32 = 34.0;

pub(super) fn picker_width(window: f32) -> f32 {
    if window < 460.0 { 96.0 } else { 128.0 }
}

/// The faint face of a button that holds words.
fn face(ui: &Ui, at: Rect) {
    let wash = ui.visuals().text_color().gamma_multiply(0.06);
    ui.painter().rect_filled(at, CornerRadius::same(6), wash);
}

/// A button of the toolbar or the picker, `on` while chosen: its response and its ink.
fn chip(ui: &Ui, at: Rect, name: &str, on: bool) -> (egui::Response, Color32) {
    let response = widgets::button_area(ui, at, Id::unique(("playlist-chip", name)), name);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    let el = element::BUTTON.attribute("kind", "window").response(&response).attr(element::Checked, on).enter();
    let ink = widgets::hover_face(ui, ui.painter(), at, &el, &response, on, 6.0);
    if response.has_focus() {
        ui.painter().rect_stroke(at, 6.0, Stroke::new(2.0, element::accent_ink()), StrokeKind::Inside);
    }
    (response, ink)
}

fn words(ui: &Ui, at: Rect, text: &str, ink: Color32) {
    let font = theme::ui_font_weight(ui.ctx(), 12.5, theme::UI_BOLD);
    widgets::text_in(ui.painter(), at.shrink2(vec2(6.0, 0.0)), Align2::CENTER_CENTER, text, font, ink);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn picker(
    ui: &mut Ui,
    area: Rect,
    model: &Model,
    playable: &[u32],
    current: &mut Option<ContentId>,
    state: &mut Playlist,
    actions: &mut Vec<Action>,
) {
    let inner = area.shrink(6.0);
    let new = Rect::from_min_size(inner.min, vec2(inner.width(), 26.0));
    face(ui, new);
    let (response, ink) = chip(ui, new, "New pattern", false);
    words(ui, new, if area.width() < 110.0 { "+ New" } else { "New pattern" }, ink);
    if response.clicked() {
        // The current pattern's channels, else a channel for every track with a lane.
        let tracks = current
            .and_then(|id| model.patterns.iter().find(|p| p.id == id))
            .map_or_else(|| playable.to_vec(), |p| p.channels.iter().map(|t| t.0).collect());
        actions.push(Action::new("pattern.create", json!({ "tracks": tracks })));
    }
    let list = Rect::from_min_max(pos2(inner.left(), new.bottom() + 6.0), inner.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("playlist-patterns").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for p in &model.patterns {
                let on = *current == Some(p.id);
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ITEM), Sense::click_and_drag());
                let label = format!("Pattern {}", p.name);
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label.clone()));
                let text = ui.visuals().text_color();
                let wash = if on {
                    0.12
                } else if response.hovered() {
                    0.08
                } else {
                    0.035
                };
                ui.painter().rect_filled(rect, CornerRadius::same(8), text.gamma_multiply(wash));
                let swatch = Rect::from_min_size(rect.min + vec2(7.0, 8.0), vec2(8.0, 8.0));
                ui.painter().rect_filled(swatch, CornerRadius::same(2), p.fill);
                let font = theme::ui_font_weight(ui.ctx(), 12.0, theme::UI_BOLD);
                let uses = if p.uses == 0 { String::new() } else { format!("×{}", p.uses) };
                let used = widgets::text_width(ui, &uses, font.clone());
                let name = Rect::from_min_max(
                    pos2(swatch.right() + 6.0, rect.top() + 4.0),
                    pos2(rect.right() - used - 10.0, rect.top() + 20.0),
                );
                widgets::text_in(ui.painter(), name, Align2::LEFT_CENTER, &p.name, font.clone(), text);
                let at = pos2(rect.right() - 6.0, name.center().y);
                ui.painter().text(at, Align2::RIGHT_CENTER, uses, font, element::caption_ink());
                // The notes, small.
                let mini = Rect::from_min_max(rect.min + vec2(7.0, 25.0), rect.max - vec2(7.0, 5.0));
                let per_beat = if p.length > 0.0 { mini.width() / p.length as f32 } else { 0.0 };
                for (time, duration, y) in p.notes.iter().filter(|n| n.0 < p.length) {
                    let left = mini.left() + *time as f32 * per_beat;
                    let width = (*duration as f32 * per_beat - 1.0).max(1.5).min(mini.right() - left);
                    let note =
                        Rect::from_min_size(pos2(left, mini.top() + y * (mini.height() - 2.0)), vec2(width, 2.0));
                    ui.painter().rect_filled(note, CornerRadius::ZERO, p.fill);
                }
                if response.has_focus() {
                    let ring = Stroke::new(2.0, element::accent_ink());
                    ui.painter().rect_stroke(rect, CornerRadius::same(8), ring, StrokeKind::Inside);
                }
                if response.clicked() || response.drag_started_by(PointerButton::Primary) {
                    *current = Some(p.id);
                }
                if response.drag_started_by(PointerButton::Primary) {
                    state.gesture = Some(Gesture::Drop { pattern: p.id });
                }
            }
        });
    });
}

/// Places the toolbar's items left to right, on a new line when one does not fit.
struct Flow {
    area: Rect,
    x: f32,
    y: f32,
}

impl Flow {
    fn take(&mut self, width: f32) -> Rect {
        let width = width.min(self.area.width() - 16.0).max(0.0);
        if self.x + width > self.area.right() - 8.0 && self.x > self.area.left() + 8.0 {
            self.x = self.area.left() + 8.0;
            self.y += LINE - 4.0;
        }
        let at = Rect::from_min_size(pos2(self.x, self.y + (LINE - TOOL) / 2.0), vec2(width, TOOL));
        self.x += width + 2.0;
        at
    }

    fn gap(&mut self) {
        self.x += 8.0;
    }
}

/// The Slip tool's glyph: the contents going either way between two edges.
fn slip_glyph(painter: &egui::Painter, at: Rect, ink: Color32) {
    let c = at.center();
    let stroke = Stroke::new(1.2, ink);
    let line = |a: (f32, f32), b: (f32, f32)| painter.line_segment([c + vec2(a.0, a.1), c + vec2(b.0, b.1)], stroke);
    line((-7.0, -5.0), (-7.0, 5.0));
    line((7.0, -5.0), (7.0, 5.0));
    line((-4.0, 0.0), (4.0, 0.0));
    line((-4.0, 0.0), (-1.5, -2.5));
    line((-4.0, 0.0), (-1.5, 2.5));
    line((4.0, 0.0), (1.5, -2.5));
    line((4.0, 0.0), (1.5, 2.5));
}

/// The toolbar in `area`'s top: returns where it ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn toolbar(
    ui: &mut Ui,
    area: Rect,
    state: &mut Playlist,
    edited: Option<(TrackId, Placed)>,
    current: Option<ContentId>,
    model: &Model,
    channels: &[(TrackId, String)],
    open: &mut Option<(TrackId, ClipId)>,
    actions: &mut Vec<Action>,
) -> f32 {
    // The chosen tool wears the chosen pattern's color.
    let fill = current.and_then(|id| model.patterns.iter().find(|p| p.id == id)).map(|p| p.fill);
    let mut flow = Flow { area, x: area.left() + 8.0, y: area.top() };
    for (tool, name, _, letter) in Tool::ALL {
        let at = flow.take(TOOL);
        let on = state.tool == tool;
        let (response, mut ink) = chip(ui, at, &format!("{name} tool"), on);
        if on && let Some(fill) = fill {
            ui.painter().rect_filled(at, CornerRadius::same(6), fill);
            ink = theme::text_on(fill);
        }
        let icon = match tool {
            Tool::Draw => Some(IconButton::Draw),
            Tool::Paint => Some(IconButton::Paint),
            Tool::Delete => Some(IconButton::Erase),
            Tool::Mute => Some(IconButton::Mute),
            Tool::Slice => Some(IconButton::Slice),
            Tool::Select => Some(IconButton::Select),
            Tool::Slip => None,
        };
        match icon {
            Some(icon) => icon.draw(ui.painter(), at, ink, 1.0),
            None => slip_glyph(ui.painter(), at, ink),
        }
        if response.on_hover_text(format!("{name} ({letter})")).clicked() {
            state.tool = tool;
        }
    }

    flow.gap();
    let at = flow.take(86.0);
    face(ui, at);
    let (response, ink) = chip(ui, at, "Playlist snap", false);
    words(ui, at, &format!("Snap {}", state.snap.name()), ink);
    egui::Popup::menu(&response).show(|ui| {
        for (snap, name) in Snap::ALL {
            if menu::item(ui, name, state.snap == snap).clicked() {
                state.snap = snap;
                ui.close();
            }
        }
    });

    flow.gap();
    for (name, sign, by) in [("Zoom out", "−", 0.8), ("Zoom in", "+", 1.25)] {
        let at = flow.take(TOOL);
        let (response, ink) = chip(ui, at, name, false);
        words(ui, at, sign, ink);
        if response.on_hover_text(format!("{name} (Ctrl+wheel)")).clicked() {
            state.zoom = (state.zoom * by).clamp(ZOOM.0, ZOOM.1);
        }
    }

    if let Some((track, clip)) = edited
        && let Some(p) = model.patterns.get(clip.pattern)
    {
        flow.gap();
        let shown = channels.iter().find(|c| c.0 == track).map_or("", |c| c.1.as_str());
        let font = theme::ui_font_weight(ui.ctx(), 12.5, theme::UI_BOLD);
        let at = flow.take(widgets::text_width(ui, shown, font.clone()).min(120.0) + 34.0);
        face(ui, at);
        let (response, ink) = chip(ui, at, "Playlist channel", false);
        words(ui, Rect::from_min_max(at.min, at.max - vec2(12.0, 0.0)), shown, ink);
        let tip = at.right_center() - vec2(10.0, 0.0);
        let arrow = vec![tip + vec2(-3.5, -2.0), tip + vec2(3.5, -2.0), tip + vec2(0.0, 2.5)];
        ui.painter().add(egui::Shape::convex_polygon(arrow, ink, Stroke::NONE));
        egui::Popup::menu(&response.on_hover_text("Channel")).show(|ui| {
            for (id, name) in channels {
                if menu::item(ui, name, *id == track).clicked() {
                    *open = Some((*id, clip.clip));
                    ui.close();
                }
            }
        });
        if p.uses > 1 {
            let width = widgets::text_width(ui, "Make unique", font) + 16.0;
            let at = flow.take(width);
            face(ui, at);
            let (response, ink) = chip(ui, at, "Make unique", false);
            words(ui, at, "Make unique", ink);
            if response.clicked() {
                actions.push(Action::new("pattern.makeUnique", json!({ "clip": clip.clip.0 })));
            }
        }
    }
    flow.y + LINE
}
