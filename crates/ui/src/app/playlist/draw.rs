// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid, the placed patterns, the ruler and the rows' heads. The grid's colors are the theme's
//! `playlist-grid` and `playlist-clip`; a pattern's color is its own.

use egui::{Align2, Color32, Id, Painter, Shape, Ui};

use super::gesture::{Done, Geo, Gesture, Move};
use super::*;
use crate::kit::{motion, theme, widgets};

/// Everything the drawing reads.
pub(super) struct Scene<'a> {
    pub model: &'a Model,
    pub state: &'a Playlist,
    pub done: &'a Done,
    pub geo: Geo,
    /// What the scroll shows, the ruler and the heads included.
    pub view: Rect,
    /// The part of it the rows scroll in.
    pub body: Rect,
    pub rows: usize,
    pub bar: f64,
    pub end: f64,
    /// The song position, `None` in Pattern mode.
    pub playhead: Option<f64>,
    /// The song position while it plays.
    pub sounding: Option<f64>,
    pub markers: &'a [(f64, String)],
}

impl Scene<'_> {
    /// The bars on screen.
    fn bars(&self) -> std::ops::RangeInclusive<usize> {
        let first = (self.geo.beat(self.body.left()) / self.bar).floor().max(0.0) as usize;
        let shown = (f64::from(self.body.width() / self.geo.zoom) / self.bar).ceil().max(0.0) as usize + 1;
        first..=first + shown.min(4096)
    }
}

fn grid_color(kind: &'static str) -> Color32 {
    element::PLAYLIST_GRID.attribute("kind", kind).look().color()
}

fn muted_ink() -> Color32 {
    element::PLAYLIST_CLIP.attr(element::Muted, true).look().color()
}

pub(super) fn grid(ui: &Ui, scene: &Scene) {
    let painter = ui.painter().with_clip_rect(scene.body);
    let (geo, body) = (scene.geo, scene.body);
    let el = element::PLAYLIST_GRID.enter();
    let (line, band) = (el.color(), el.background());
    for row in (0..scene.rows).step_by(2) {
        let at = Rect::from_x_y_ranges(body.x_range(), geo.y(row)..=geo.y(row + 1));
        painter.rect_filled(at, CornerRadius::ZERO, band);
    }
    for n in scene.bars() {
        let from = n as f64 * scene.bar;
        painter.vline(geo.x(from), body.y_range(), Stroke::new(1.0, line));
        if geo.zoom >= 14.0 {
            for b in 1..scene.bar.ceil().min(64.0) as usize {
                let faint = Stroke::new(1.0, line.gamma_multiply(0.4));
                painter.vline(geo.x(from + b as f64), body.y_range(), faint);
            }
        }
    }
    for row in 0..=scene.rows {
        painter.hline(body.x_range(), geo.y(row), Stroke::new(1.0, line.gamma_multiply(0.7)));
    }
    let marker = Stroke::new(1.0, grid_color("marker").gamma_multiply(0.5));
    for (beat, _) in scene.markers {
        painter.vline(geo.x(*beat), body.y_range(), marker);
    }
}

/// How a block looks.
#[derive(Clone, Copy, Default)]
struct Look {
    /// How far lit, 0 to 1: the song plays over it.
    playing: f32,
    selected: bool,
    muted: bool,
    /// Where something would land: half there.
    ghost: bool,
}

/// The notes of `pattern` as a place of `length` beats from `offset` plays them, inside `rect`.
fn notes(
    painter: &Painter,
    rect: Rect,
    pattern: &Pattern,
    (length, offset, repeat): (f64, f64, Option<LoopRange>),
    ink: Color32,
) {
    if length <= 0.0 || rect.height() < 4.0 {
        return;
    }
    let per_beat = rect.width() / length as f32;
    // The pattern's beats from `from` to `to`, shown at `at` beats into the place.
    let part = |from: f64, to: f64, at: f64| {
        for (time, duration, y) in pattern.notes.iter().filter(|n| n.0 >= from && n.0 < to) {
            let start = at + (time - from);
            if start >= length {
                continue;
            }
            let left = rect.left() + start as f32 * per_beat;
            let width = (duration.min(to - time) as f32 * per_beat - 1.0).max(1.5);
            let top = rect.top() + y * (rect.height() - 2.0);
            let note = Rect::from_min_size(pos2(left, top), vec2(width.min(rect.right() - left), 2.0));
            painter.rect_filled(note, CornerRadius::ZERO, ink);
        }
    };
    match repeat.filter(|r| r.end - r.start > 1e-6) {
        None => part(offset, offset + length, 0.0),
        Some(r) => {
            let first = if offset >= r.end { r.start } else { offset };
            part(first, r.end, 0.0);
            let mut at = r.end - first;
            for _ in 0..512 {
                if at >= length {
                    break;
                }
                part(r.start, r.end, at);
                at += r.end - r.start;
            }
        }
    }
}

fn block(ui: &Ui, painter: &Painter, rect: Rect, pattern: &Pattern, c: &Placed, look: Look) {
    let el = element::PLAYLIST_CLIP.enter();
    let radius = el.radius_or(6.0);
    let fill = if look.muted { muted_ink() } else { pattern.fill };
    let strength = if look.ghost { 0.5 } else { 1.0 };
    let behind = ui.visuals().panel_fill;
    painter.rect_filled(rect, radius, behind.gamma_multiply(strength));
    let wash = if look.muted { 0.14 } else { 0.24 + 0.1 * look.playing };
    painter.rect_filled(rect, radius, fill.gamma_multiply(wash * strength));
    if look.playing > 0.0 {
        let lit = element::PLAYLIST_CLIP.attr(element::Playing, true).look().background();
        painter.rect_filled(rect, radius, lit.gamma_multiply(look.playing));
        let rim = Stroke::new(1.0, fill.gamma_multiply(look.playing));
        painter.rect_stroke(rect, radius, rim, StrokeKind::Inside);
    }
    // Words and notes: the pattern's color, toward the text's while the block is lit (the text's
    // alone on a light look, where that color would not read).
    let text = ui.visuals().text_color();
    let ink = if ui.visuals().dark_mode || look.muted { motion::mix(fill, text, 0.6 * look.playing) } else { text };
    let ink = ink.gamma_multiply(strength);
    let inner = painter.with_clip_rect(rect.shrink(1.0).intersect(painter.clip_rect()));
    let name = Rect::from_min_max(rect.min + vec2(7.0, 3.0), pos2(rect.right() - 4.0, rect.top() + 18.0));
    if name.width() >= 10.0 {
        let font = theme::ui_font_weight(ui.ctx(), 12.0, theme::UI_BOLD);
        widgets::text_in(&inner, name, Align2::LEFT_CENTER, &pattern.name, font, ink);
    }
    let under = Rect::from_min_max(rect.min + vec2(1.0, 21.0), rect.max - vec2(1.0, 3.0));
    notes(&inner, under, pattern, (c.length, c.offset, c.repeat), ink);
    if look.selected {
        painter.rect_stroke(rect, radius, Stroke::new(1.5, el.border()), StrokeKind::Inside);
    }
}

fn ring(painter: &Painter, rect: Rect, ok: bool) {
    let color = if ok { element::accent_ink() } else { element::error_ink() };
    let radius = element::PLAYLIST_CLIP.enter().radius_or(6.0);
    painter.rect_stroke(rect, radius, Stroke::new(2.0, color), StrokeKind::Inside);
}

/// A block where a pattern would land.
fn ghost(ui: &Ui, scene: &Scene, painter: &Painter, pattern: &Pattern, row: usize, start: f64) {
    let c = Placed {
        clip: ClipId(0),
        pattern: 0,
        row,
        start,
        length: pattern.length,
        offset: 0.0,
        repeat: None,
        enabled: true,
    };
    block(ui, painter, scene.geo.block(row, start, c.length), pattern, &c, Look { ghost: true, ..Look::default() });
}

pub(super) fn places(ui: &mut Ui, scene: &Scene) {
    let painter = ui.painter().with_clip_rect(scene.body);
    let (model, state, geo) = (scene.model, scene.state, scene.geo);
    for c in &model.placed {
        let Some(pattern) = model.patterns.get(c.pattern) else { continue };
        let mut shown = *c;
        let mut look =
            Look { selected: state.selected.contains(&c.clip), muted: !c.enabled, playing: 0.0, ghost: false };
        let playing = !look.muted && scene.sounding.is_some_and(|b| b >= c.start && b < c.end());
        let id = Id::unique(("playlist-playing", c.clip.0));
        look.playing = motion::toward(ui.ctx(), id, playing, motion::VALUE);
        match &state.gesture {
            Some(Gesture::Move { clips, to: Some(Move { copy: false, .. }), .. }) => {
                look.ghost = clips.contains(&c.clip);
            }
            Some(Gesture::Delete { clips, .. }) => look.ghost = clips.contains(&c.clip),
            Some(Gesture::Mute { clips, enabled, .. }) if clips.contains(&c.clip) => look.muted = !enabled,
            Some(Gesture::Resize { clip, start, length, .. }) if *clip == c.clip => {
                if c.repeat.is_none() {
                    shown.offset += start - c.start;
                }
                (shown.start, shown.length) = (*start, *length);
            }
            Some(Gesture::Slip { clip, offset, .. }) if *clip == c.clip => shown.offset = *offset,
            _ => {}
        }
        let rect = geo.block(shown.row, shown.start, shown.length);
        if !rect.intersects(scene.body) {
            continue;
        }
        block(ui, &painter, rect, pattern, &shown, look);
        let spoken = format!(
            "Clip {} row {} beat {}{}{}{}",
            pattern.name,
            c.row + 1,
            c.start,
            if c.enabled { "" } else { ", muted" },
            if look.selected { ", selected" } else { "" },
            if playing { ", playing" } else { "" },
        );
        let seen = rect.intersect(scene.body);
        let response = ui.interact(seen, Id::unique(("playlist-clip", c.clip.0)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &spoken));
    }
    match &state.gesture {
        Some(Gesture::Move { clips, to: Some(to), .. }) => {
            for c in clips.iter().filter_map(|id| model.place(*id)) {
                let Some(pattern) = model.patterns.get(c.pattern) else { continue };
                let row = c.row.saturating_add_signed(to.rows);
                let mut there = *c;
                (there.row, there.start) = (row, c.start + to.beats);
                let rect = geo.block(there.row, there.start, there.length);
                let look = Look { muted: !c.enabled, ghost: !to.ok, ..Look::default() };
                block(ui, &painter, rect, pattern, &there, look);
                ring(&painter, rect, to.ok);
            }
        }
        Some(Gesture::Paint { row, starts, .. }) => {
            let current = scene.done.current.and_then(|id| model.patterns.iter().find(|p| p.id == id));
            if let Some(p) = current {
                for start in starts {
                    ghost(ui, scene, &painter, p, *row, *start);
                }
            }
        }
        Some(Gesture::Select { from, to, on: None, .. }) => {
            let at = |p: (f64, f32)| pos2(geo.x(p.0), geo.top + p.1 * ROW);
            let rect = Rect::from_two_pos(at(*from), at(*to));
            let color = element::accent_ink();
            painter.rect_filled(rect, CornerRadius::same(2), color.gamma_multiply(0.12));
            painter.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0, color), StrokeKind::Inside);
        }
        _ => {}
    }
    if let Some((id, row, start)) = scene.done.ghost
        && let Some(p) = model.patterns.iter().find(|p| p.id == id)
    {
        ghost(ui, scene, &painter, p, row, start);
    }
    // Where the song ends.
    if scene.end > 0.0 {
        painter.vline(geo.x(scene.end), scene.body.y_range(), Stroke::new(1.0, grid_color("end")));
    }
    if model.placed.is_empty() {
        let words = if model.patterns.is_empty() {
            "No patterns yet. Press New pattern."
        } else {
            "Click a row to place the chosen pattern."
        };
        let font = theme::ui_font_weight(ui.ctx(), 13.0, theme::UI_BOLD);
        painter.text(scene.body.center(), Align2::CENTER_CENTER, words, font, element::hint_ink());
    }
}

/// The ruler with its bars and markers, and the song position down the grid.
pub(super) fn ruler(ui: &Ui, scene: &Scene) {
    let (geo, body, view) = (scene.geo, scene.body, scene.view);
    let ruler = Rect::from_min_max(pos2(body.left(), view.top()), pos2(view.right(), body.top()));
    let painter = ui.painter().with_clip_rect(ruler);
    let el = element::PLAYLIST_GRID.attribute("kind", "head").enter();
    let line = element::PLAYLIST_GRID.enter().color();
    painter.rect_filled(ruler, CornerRadius::ZERO, el.background());
    painter.hline(ruler.x_range(), ruler.bottom() - 0.5, Stroke::new(1.0, line));
    let wide = scene.bar as f32 * geo.zoom;
    let every = [1, 2, 4, 8, 16].into_iter().find(|e| *e as f32 * wide >= 34.0).unwrap_or(32);
    let font = theme::ui_font_weight(ui.ctx(), 11.0, theme::UI_BOLD);
    for n in scene.bars().filter(|n| n % every == 0) {
        let at = geo.x(n as f64 * scene.bar);
        painter.vline(at, ruler.center().y..=ruler.bottom(), Stroke::new(1.0, line));
        painter.text(pos2(at + 5.0, ruler.center().y), Align2::LEFT_CENTER, n + 1, font.clone(), el.color());
    }
    let marker = grid_color("marker");
    for (beat, name) in scene.markers {
        let at = geo.x(*beat);
        let words = widgets::text_width(ui, name, font.clone());
        let flag = Rect::from_min_size(pos2(at, ruler.top() + 3.0), vec2(words + 10.0, ruler.height() - 7.0));
        painter.rect_filled(flag, CornerRadius::same(3), el.background());
        painter.rect_filled(flag, CornerRadius::same(3), marker.gamma_multiply(0.24));
        painter.vline(at, flag.top()..=ruler.bottom(), Stroke::new(1.5, marker));
        painter.text(flag.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, name, font.clone(), marker);
    }
    if let Some(at) = scene.playhead.map(|beat| geo.x(beat))
        && at >= body.left()
    {
        let color = grid_color("playhead");
        let over = ui.painter().with_clip_rect(Rect::from_min_max(ruler.min, body.max));
        over.vline(at, ruler.top()..=body.bottom(), Stroke::new(1.5, color));
        let cap = vec![pos2(at - 5.0, ruler.top()), pos2(at + 5.0, ruler.top()), pos2(at, ruler.top() + 7.0)];
        over.add(Shape::convex_polygon(cap, color, Stroke::NONE));
    }
}

/// The rows' heads: a name, renamed by a double click, and the row's mute switch.
pub(super) fn heads(
    ui: &mut Ui,
    scene: &Scene,
    renaming: &mut Option<(usize, String, bool)>,
    actions: &mut Vec<Action>,
) {
    let (geo, body, view, model) = (scene.geo, scene.body, scene.view, scene.model);
    let el = element::PLAYLIST_GRID.attribute("kind", "head").enter();
    let line = element::PLAYLIST_GRID.enter().color();
    let all = Rect::from_min_max(view.min, pos2(body.left(), view.bottom()));
    let painter = ui.painter().with_clip_rect(all);
    painter.rect_filled(all, CornerRadius::ZERO, el.background());
    painter.vline(all.right() - 0.5, all.y_range(), Stroke::new(1.0, line));
    let shown = Rect::from_min_max(pos2(all.left(), body.top()), all.max);
    let names = painter.with_clip_rect(shown);
    let font = theme::ui_font_weight(ui.ctx(), 12.0, theme::UI_BOLD);
    for row in 0..scene.rows {
        let at = Rect::from_min_max(pos2(all.left(), geo.y(row)), pos2(all.right() - 1.0, geo.y(row + 1)));
        if !at.intersects(shown) {
            // A name field scrolled out of sight is given up.
            renaming.take_if(|r| r.0 == row);
            continue;
        }
        names.hline(at.x_range(), at.top(), Stroke::new(1.0, line.gamma_multiply(0.7)));
        let on = model.rows.get(row).and_then(|r| r.on);
        let muted = on == Some(false);
        let ink = if muted { muted_ink().gamma_multiply(0.6) } else { el.color() };
        let switch = Rect::from_center_size(pos2(at.right() - 16.0, at.center().y), vec2(24.0, 24.0));
        let name =
            Rect::from_min_max(pos2(at.left() + 9.0, at.top() + 8.0), pos2(switch.left() - 2.0, at.bottom() - 8.0));
        let words = model.row_name(row);

        match renaming.take() {
            Some((editing, mut draft, focus)) if editing == row => {
                let id = Id::unique("playlist-row-rename");
                let edit = egui::TextEdit::singleline(&mut draft).id(id).char_limit(64);
                let response = widgets::text_input_at(ui, name.expand2(vec2(4.0, 0.0)), edit);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Row name"));
                if focus {
                    response.request_focus();
                    // The whole name is selected, so that typing replaces it.
                    let mut field = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                    let end = egui::text::CCursor::new(draft.chars().count());
                    let whole = egui::text::CCursorRange::two(egui::text::CCursor::new(0), end);
                    field.cursor.set_char_range(Some(whole));
                    field.store(ui.ctx(), id);
                    *renaming = Some((editing, draft, false));
                } else if response.lost_focus() {
                    let new = draft.trim();
                    if !ui.input(|i| i.key_pressed(Key::Escape)) && !new.is_empty() && new != words {
                        actions.push(Action::new("lane.rename", json!({ "row": row, "name": new })));
                    }
                } else {
                    *renaming = Some((editing, draft, false));
                }
            }
            other => {
                *renaming = other;
                widgets::text_in(&names, name, Align2::LEFT_CENTER, &words, font.clone(), ink);
                let seen = name.intersect(shown);
                if seen.is_positive() {
                    let response = ui.interact(seen, Id::unique(("playlist-row", row)), Sense::click());
                    let spoken = format!("Name of row {}: {words}", row + 1);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &spoken));
                    if response.double_clicked() {
                        *renaming = Some((row, words.clone(), true));
                    }
                }
            }
        }

        let seen = switch.intersect(shown);
        if !seen.is_positive() {
            continue;
        }
        let spoken = format!("Mute row {}", row + 1);
        let response = ui.interact(seen, Id::unique(("playlist-mute", row)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, on.is_some(), muted, &spoken));
        let strength = if on.is_none() { 0.35 } else { 1.0 };
        if response.hovered() && on.is_some() {
            names.rect_filled(switch, CornerRadius::same(6), el.color().gamma_multiply(0.12));
        }
        // Lit while the row sounds, hollow while it is muted.
        if muted {
            names.circle_stroke(switch.center(), 4.0, Stroke::new(1.5, ink));
        } else {
            names.circle_filled(switch.center(), 4.0, element::accent_ink().gamma_multiply(strength));
        }
        if response.has_focus() {
            names.rect_stroke(switch, 6.0, Stroke::new(2.0, element::accent_ink()), StrokeKind::Inside);
        }
        if response.clicked() && on.is_some() {
            let clips: Vec<ClipId> = model.placed.iter().filter(|c| c.row == row).map(|c| c.clip).collect();
            actions.push(on_places("pattern.setEnabled", &clips, json!({ "enabled": muted })));
        }
        response.on_hover_text(if muted { "Unmute the row" } else { "Mute the row" });
    }
}
