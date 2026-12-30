// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Beside the grid, the picker: the patterns to choose from or drag in. In the window's title bar,
//! the toolbar with the tools, the snap, the zoom and the channel of the pattern being edited.

use egui::{Align2, Color32, Id, Ui};

use super::gesture::Gesture;
use super::*;
use crate::interaction::toolbar::IconButton;
use crate::kit::{menu, theme, widgets};

const ITEM: f32 = 46.0;
const TOOL: f32 = 28.0;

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
    new_pattern: Option<Action>,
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
        actions.extend(new_pattern);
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

/// One thing of the toolbar, in the order they stand.
#[derive(Clone, Copy)]
enum Item {
    Tool(Tool),
    Snap,
    Zoom(bool),
    Channel,
    MakeUnique,
}

/// Room between two groups.
const GAP: f32 = 8.0;
/// The room the overflow button takes.
const MORE: f32 = TOOL + 2.0;

/// How many of the items, `widths` each, stand in `room`: all of them, or as many as leave room
/// for the button that opens the others.
fn shown(widths: &[f32], room: f32) -> usize {
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut taken = MORE;
    widths
        .iter()
        .take_while(|width| {
            taken += **width;
            taken <= room
        })
        .count()
}

/// Everything the toolbar's items read and change.
pub(super) struct Toolbar<'a> {
    pub state: &'a mut Playlist,
    /// The pattern of the block being edited, and the channel it is edited in.
    pub edited: Option<(TrackId, Placed)>,
    pub current: Option<ContentId>,
    pub model: &'a Model,
    pub channels: &'a [(TrackId, String)],
    pub open: &'a mut Option<(TrackId, ClipId)>,
    pub actions: &'a mut Vec<Action>,
}

fn tool_icon(painter: &egui::Painter, tool: Tool, at: Rect, ink: Color32) {
    let icon = match tool {
        Tool::Draw => IconButton::Draw,
        Tool::Paint => IconButton::Paint,
        Tool::Delete => IconButton::Erase,
        Tool::Mute => IconButton::Mute,
        Tool::Slice => IconButton::Slice,
        Tool::Select => IconButton::Select,
        Tool::Slip => return slip_glyph(painter, at, ink),
    };
    icon.draw(painter, at, ink, 1.0);
}

fn arrow(painter: &egui::Painter, tip: egui::Pos2, ink: Color32) {
    let points = vec![tip + vec2(-3.5, -2.0), tip + vec2(3.5, -2.0), tip + vec2(0.0, 2.5)];
    painter.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
}

impl Toolbar<'_> {
    fn channel_name(&self, track: TrackId) -> &str {
        self.channels.iter().find(|c| c.0 == track).map_or("", |c| c.1.as_str())
    }

    /// The items there are now, each with its width, the room before it included.
    fn items(&self, ui: &Ui) -> Vec<(Item, f32)> {
        let step = TOOL + 2.0;
        let mut items: Vec<(Item, f32)> = Tool::ALL.iter().map(|t| (Item::Tool(t.0), step)).collect();
        items.push((Item::Snap, GAP + 88.0));
        items.push((Item::Zoom(false), GAP + step));
        items.push((Item::Zoom(true), step));
        let Some((track, clip)) = self.edited else { return items };
        let Some(pattern) = self.model.patterns.get(clip.pattern) else { return items };
        let font = theme::ui_font_weight(ui.ctx(), 12.5, theme::UI_BOLD);
        let name = widgets::text_width(ui, self.channel_name(track), font.clone()).min(120.0);
        items.push((Item::Channel, GAP + name + 36.0));
        if pattern.uses > 1 {
            items.push((Item::MakeUnique, widgets::text_width(ui, "Make unique", font) + 18.0));
        }
        items
    }

    fn zoom(&mut self, closer: bool) {
        let by = if closer { 1.25 } else { 0.8 };
        self.state.zoom = (self.state.zoom * by).clamp(ZOOM.0, ZOOM.1);
    }

    fn channel_menu(&mut self, ui: &mut Ui) {
        let Some((track, clip)) = self.edited else { return };
        for (id, name) in self.channels {
            if menu::item(ui, name, *id == track).clicked() {
                *self.open = Some((*id, clip.clip));
                ui.close();
            }
        }
    }

    fn make_unique(&mut self) {
        if let Some((_, clip)) = self.edited {
            self.actions.push(Action::new("pattern.makeUnique", json!({ "clip": clip.clip.0 })));
        }
    }

    fn button(&mut self, ui: &mut Ui, item: Item, at: Rect, fill: Option<Color32>) {
        match item {
            Item::Tool(tool) => {
                let Some(&(_, name, _, letter)) = Tool::ALL.iter().find(|t| t.0 == tool) else { return };
                let on = self.state.tool == tool;
                let (response, mut ink) = chip(ui, at, &format!("{name} tool"), on);
                if on && let Some(fill) = fill {
                    ui.painter().rect_filled(at, CornerRadius::same(6), fill);
                    ink = theme::text_on(fill);
                }
                tool_icon(ui.painter(), tool, at, ink);
                if response.on_hover_text(format!("{name} ({letter})")).clicked() {
                    self.state.tool = tool;
                }
            }
            Item::Snap => {
                face(ui, at);
                let (response, ink) = chip(ui, at, "Playlist snap", false);
                words(ui, at, &format!("Snap {}", self.state.snap.name()), ink);
                egui::Popup::menu(&response).show(|ui| {
                    for (snap, name) in Snap::ALL {
                        if menu::item(ui, name, self.state.snap == snap).clicked() {
                            self.state.snap = snap;
                            ui.close();
                        }
                    }
                });
            }
            Item::Zoom(closer) => {
                let (name, sign) = if closer { ("Zoom in", "+") } else { ("Zoom out", "−") };
                let (response, ink) = chip(ui, at, name, false);
                words(ui, at, sign, ink);
                if response.on_hover_text(format!("{name} (Ctrl+wheel)")).clicked() {
                    self.zoom(closer);
                }
            }
            Item::Channel => {
                let Some((track, _)) = self.edited else { return };
                face(ui, at);
                let (response, ink) = chip(ui, at, "Playlist channel", false);
                words(ui, Rect::from_min_max(at.min, at.max - vec2(12.0, 0.0)), self.channel_name(track), ink);
                arrow(ui.painter(), at.right_center() - vec2(10.0, 0.0), ink);
                egui::Popup::menu(&response.on_hover_text("Channel")).show(|ui| self.channel_menu(ui));
            }
            Item::MakeUnique => {
                face(ui, at);
                let (response, ink) = chip(ui, at, "Make unique", false);
                words(ui, at, "Make unique", ink);
                if response.clicked() {
                    self.make_unique();
                }
            }
        }
    }

    /// The menu with what has no room in the title bar.
    fn overflow(&mut self, ui: &mut Ui, rest: &[(Item, f32)]) {
        for &(item, _) in rest {
            match item {
                Item::Tool(tool) => {
                    let Some(&(_, name, ..)) = Tool::ALL.iter().find(|t| t.0 == tool) else { continue };
                    if menu::item(ui, name, self.state.tool == tool).clicked() {
                        self.state.tool = tool;
                        ui.close();
                    }
                }
                Item::Snap => {
                    menu::heading(ui, "Snap");
                    for (snap, name) in Snap::ALL {
                        if menu::item(ui, name, self.state.snap == snap).clicked() {
                            self.state.snap = snap;
                            ui.close();
                        }
                    }
                }
                Item::Zoom(closer) => {
                    let name = if closer { "Zoom in" } else { "Zoom out" };
                    if menu::item(ui, name, false).clicked() {
                        self.zoom(closer);
                    }
                }
                Item::Channel => {
                    menu::heading(ui, "Channel");
                    self.channel_menu(ui);
                }
                Item::MakeUnique => {
                    if menu::item(ui, "Make unique", false).clicked() {
                        self.make_unique();
                        ui.close();
                    }
                }
            }
        }
    }

    /// The toolbar, in the room the window's title bar leaves: one line, and what does not fit
    /// in a menu at its end.
    pub(super) fn show(mut self, ui: &mut Ui, room: Rect) {
        if !room.is_positive() {
            return;
        }
        // The title bar is above the contents' clip.
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(room));
        bar.set_clip_rect(room);
        let ui = &mut bar;
        // The chosen tool wears the chosen pattern's color.
        let fill = self.current.and_then(|id| self.model.patterns.iter().find(|p| p.id == id)).map(|p| p.fill);
        let items = self.items(ui);
        let widths: Vec<f32> = items.iter().map(|item| item.1).collect();
        let count = shown(&widths, room.width());
        let mut x = room.left();
        let top = room.center().y - TOOL / 2.0;
        for &(item, width) in items.iter().take(count) {
            let face = match item {
                Item::Tool(_) | Item::Zoom(_) => TOOL,
                Item::Snap => 86.0,
                Item::Channel => width - GAP - 2.0,
                Item::MakeUnique => width - 2.0,
            };
            let at = Rect::from_min_size(pos2(x + width - face - 2.0, top), vec2(face, TOOL));
            x += width;
            self.button(ui, item, at, fill);
        }
        let Some(rest) = items.get(count..).filter(|rest| !rest.is_empty()) else { return };
        let at = Rect::from_min_size(pos2(x, top), vec2(TOOL, TOOL));
        // Lit while the chosen tool is one of those inside.
        let hidden = rest.iter().any(|(item, _)| matches!(item, Item::Tool(tool) if *tool == self.state.tool));
        let (response, ink) = chip(ui, at, "More Playlist tools", hidden);
        for x in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(at.center() + vec2(x, 0.0), 1.5, ink);
        }
        egui::Popup::menu(&response.on_hover_text("More tools")).show(|ui| self.overflow(ui, rest));
    }
}

#[cfg(test)]
#[path = "panels_tests.rs"]
mod tests;
