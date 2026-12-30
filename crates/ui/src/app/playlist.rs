// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The playlist: free rows that belong to no track, with patterns placed on
//! them; picking a placed pattern opens it in the piano roll below. Everything it does is a command.

use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Sense, Stroke, pos2, vec2};
use renandaw_engine::model::{ContentId, LaneData, Project, TrackId};

use super::*;
use crate::kit::controls;
use crate::kit::element::{accent_ink, caption_ink, hint_ink};
use crate::kit::theme::rgb;

const PICKER: f32 = 168.0;
const HEAD: f32 = 64.0;
const RULER: f32 = 24.0;
const ROW: f32 = 44.0;
/// Rows always shown; one empty row follows the last one in use.
const MIN_ROWS: usize = 8;
const MAX_ROWS: usize = 64;
/// Fills of the patterns, in the order they were made: apart in hue, near in lightness.
const FILLS: [Color32; 8] = [
    rgb(0x5b8fc9),
    rgb(0xc98a4b),
    rgb(0x6aa56a),
    rgb(0xb573a8),
    rgb(0xc26a63),
    rgb(0x4fa3a0),
    rgb(0xa39a4c),
    rgb(0x8a80c9),
];

pub(super) struct Playlist {
    /// The pattern a click on an empty place puts there.
    brush: Option<ContentId>,
    /// Points per beat.
    zoom: f32,
    /// Beats a placed or moved pattern lands on; `None` is the bar.
    snap: Option<f64>,
    /// The placed pattern being dragged: its clip, and the beats from its start to the pointer.
    drag: Option<(ClipId, f64)>,
    /// Patterns there were when "New pattern" was pressed: the one made becomes the brush.
    expects: Option<usize>,
}

impl Default for Playlist {
    fn default() -> Self {
        Self { brush: None, zoom: 24.0, snap: None, drag: None, expects: None }
    }
}

struct Pattern {
    id: ContentId,
    name: String,
    length: f64,
    fill: Color32,
    channels: Vec<TrackId>,
    /// The channels with notes.
    played: Vec<TrackId>,
    /// Each note: its beat, its length, and how high it sits, 0 … 1.
    notes: Vec<(f64, f64, f32)>,
    uses: usize,
}

struct Placed {
    clip: ClipId,
    /// Index in the patterns.
    pattern: usize,
    row: usize,
    start: f64,
    length: f64,
}

fn patterns_of(project: &Project) -> (Vec<Pattern>, Vec<Placed>) {
    let mut patterns: Vec<Pattern> = project
        .contents
        .iter()
        .filter(|c| c.is_pattern())
        .enumerate()
        .map(|(index, c)| {
            let all = c.lanes.iter().enumerate().flat_map(|(at, l)| {
                let notes = if let LaneData::Notes(notes) = &l.data { &notes[..] } else { &[] };
                notes.iter().map(move |n| (at, n))
            });
            // Channels stacked top to bottom, and inside each its keys.
            let count = c.lanes.len() as f32;
            let notes = all
                .map(|(at, n)| {
                    let key = 1.0 - f32::from(n.key.saturating_sub(24)).min(84.0) / 84.0;
                    (n.time, n.duration, (at as f32 + 0.15 + 0.7 * key) / count)
                })
                .collect();
            let has = |l: &&renandaw_engine::model::ContentLane| matches!(&l.data, LaneData::Notes(n) if !n.is_empty());
            let played: Vec<TrackId> = c.lanes.iter().filter(has).filter_map(|l| l.target).collect();
            Pattern {
                played,
                id: c.id,
                name: c.name.clone(),
                length: c.length,
                fill: FILLS[index % FILLS.len()],
                channels: c.lanes.iter().filter_map(|l| l.target).collect(),
                notes,
                uses: 0,
            }
        })
        .collect();
    let mut placed = Vec::new();
    for (row, lane) in project.arrangement.lanes.iter().filter(|l| l.track.is_none()).enumerate() {
        for clip in &lane.clips {
            let Some(pattern) = patterns.iter().position(|p| p.id == clip.content) else { continue };
            patterns[pattern].uses += 1;
            placed.push(Placed { clip: clip.id, pattern, row, start: clip.start, length: clip.length });
        }
    }
    (patterns, placed)
}

fn fits(placed: &[Placed], skip: Option<ClipId>, row: usize, start: f64, length: f64) -> bool {
    row < MAX_ROWS
        && !placed
            .iter()
            .any(|c| Some(c.clip) != skip && c.row == row && c.start < start + length && start < c.start + c.length)
}

fn paint_block(painter: &egui::Painter, rect: Rect, pattern: &Pattern, length: f64, chosen: bool, alpha: f32) {
    let ink = crate::kit::theme::text_on(pattern.fill);
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_filled(rect, CornerRadius::same(3), pattern.fill.gamma_multiply(alpha));
    painter.text(rect.left_top() + vec2(5.0, 2.0), Align2::LEFT_TOP, &pattern.name, FontId::proportional(12.0), ink);
    let body = Rect::from_min_max(rect.left_top() + vec2(0.0, 17.0), rect.right_bottom() - vec2(0.0, 3.0));
    let beat = rect.width() / length.max(0.01) as f32;
    for &(time, duration, y) in pattern.notes.iter().filter(|n| n.0 < length) {
        let from = pos2(rect.left() + time as f32 * beat, body.top() + y * body.height());
        let size = vec2((duration as f32 * beat - 1.0).max(1.5), 2.0);
        painter.rect_filled(Rect::from_min_size(from, size), CornerRadius::ZERO, ink.gamma_multiply(0.75));
    }
    if chosen {
        painter.rect_stroke(rect, CornerRadius::same(3), Stroke::new(2.0, ink), egui::StrokeKind::Inside);
    }
}

impl App {
    /// Selects the placed pattern `clip` on its channel `track`, which an open Piano Roll then
    /// shows; `edit` opens the Piano Roll on it, with the keys.
    fn pick_placed(&mut self, track: TrackId, clip: ClipId, edit: bool) {
        self.arrangement.select_one(track);
        self.arrangement.select_clip(track, clip);
        self.arrangement.clip_opened |= edit;
    }

    /// Takes the selected block off its row, as a right-click on it does.
    pub(super) fn unplace_selected(&mut self) -> Option<Action> {
        let (_, clip) = self.arrangement.selected_clip()?;
        let (_, placed) = patterns_of(self.session()?.project());
        let block = placed.iter().find(|c| c.clip == clip)?;
        self.arrangement.clear_selected_clip();
        Some(Action::new("pattern.unplace", json!({ "start": block.start, "row": block.row })))
    }

    pub(super) fn playlist_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Some(session) = self.session() else { return };
        let project = session.project();
        let bar = project.transport.time_signature.bar_beats();
        let (patterns, placed) = patterns_of(project);
        let playable: Vec<u32> = project
            .tracks
            .iter()
            .filter(|t| project.arrangement.lanes.iter().any(|l| l.track == Some(t.id)))
            .map(|t| t.id.0)
            .collect();
        let monitor = session.player().map(|p| p.monitor());
        let (running, beat, start_beat) =
            monitor.map_or((false, 0.0, 0.0), |m| (m.running(), m.beat(), m.start_beat()));
        let picked = self.arrangement.selected_clip();
        // The channels of the pattern being edited, by name.
        let edited = picked.and_then(|(track, clip)| Some((track, placed.iter().find(|c| c.clip == clip)?)));
        let channels: Vec<(TrackId, String)> = edited
            .and_then(|(_, clip)| patterns.get(clip.pattern))
            .map(|p| p.channels.iter().map(|t| (*t, project.shown_track_name(*t))).collect())
            .unwrap_or_default();
        let Some(mut state) = self.playlist.take() else { return };
        if state.expects.is_some_and(|before| patterns.len() > before) {
            state.expects = None;
            state.brush = patterns.last().map(|p| p.id);
        }
        if !patterns.iter().any(|p| Some(p.id) == state.brush) {
            state.brush = patterns.first().map(|p| p.id);
        }
        let brush = patterns.iter().position(|p| Some(p.id) == state.brush);
        let mut open: Option<(TrackId, ClipId)> = None;
        let mut edit = false;

        let area = ui.max_rect();
        let text = ui.visuals().text_color();
        let line = |strength: f32| Stroke::new(1.0, text.gamma_multiply(strength));

        // The patterns, on the left.
        let side = Rect::from_min_size(area.min, vec2(PICKER, area.height())).shrink(8.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
            ui.set_clip_rect(side.intersect(ui.clip_rect()));
            if controls::button(ui, "New pattern").clicked() {
                let tracks =
                    brush.and_then(|b| patterns.get(b)).map_or(playable, |p| p.channels.iter().map(|t| t.0).collect());
                actions.push(Action::new("pattern.create", json!({ "tracks": tracks })));
                state.expects = Some(patterns.len());
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("playlist-patterns").show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (index, p) in patterns.iter().enumerate() {
                    let on = brush == Some(index);
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                    let label = format!("Pattern {}", p.name);
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label.clone()));
                    let wash = if on {
                        0.16
                    } else if response.hovered() {
                        0.08
                    } else {
                        0.0
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(3), text.gamma_multiply(wash));
                    let swatch = Rect::from_min_size(rect.left_top() + vec2(6.0, 7.0), vec2(12.0, 12.0));
                    ui.painter().rect_filled(swatch, CornerRadius::same(2), p.fill);
                    let names = Rect::from_min_max(rect.min, rect.max - vec2(30.0, 0.0));
                    let at = names.left_center() + vec2(26.0, 0.0);
                    let font = FontId::proportional(13.0);
                    ui.painter().with_clip_rect(names).text(at, Align2::LEFT_CENTER, &p.name, font, text);
                    let uses = if p.uses == 0 { String::new() } else { format!("×{}", p.uses) };
                    let at = rect.right_center() - vec2(6.0, 0.0);
                    ui.painter().text(at, Align2::RIGHT_CENTER, uses, FontId::proportional(12.0), caption_ink());
                    if response.has_focus() {
                        let ring = Stroke::new(1.5, accent_ink());
                        ui.painter().rect_stroke(rect, CornerRadius::same(3), ring, egui::StrokeKind::Inside);
                    }
                    if response.clicked() {
                        state.brush = Some(p.id);
                    }
                }
            });
        });

        // Over the rows: the snap, the zoom, and the channels of the pattern being edited.
        let right = Rect::from_min_max(pos2(area.left() + PICKER, area.top()), area.max);
        let tools = Rect::from_min_size(right.min, vec2(right.width(), 34.0)).shrink2(vec2(8.0, 5.0));
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(tools).layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.set_clip_rect(tools.intersect(ui.clip_rect()));
                ui.label("Snap");
                for (name, beats) in [("Bar", None), ("Beat", Some(1.0)), ("Step", Some(0.25))] {
                    if ui.selectable_label(state.snap == beats, name).clicked() {
                        state.snap = beats;
                    }
                }
                ui.separator();
                for (name, by) in [("Zoom out", 0.8), ("Zoom in", 1.25)] {
                    if controls::button(ui, name).clicked() {
                        state.zoom = (state.zoom * by).clamp(6.0, 160.0);
                    }
                }
                if let Some((track, clip)) = edited {
                    ui.separator();
                    if let Some(p) = patterns.get(clip.pattern) {
                        ui.label("Channel");
                        for (id, name) in &channels {
                            if ui.selectable_label(*id == track, name).clicked() {
                                open = Some((*id, clip.clip));
                            }
                        }
                        ui.separator();
                        if p.uses > 1 && controls::button(ui, "Make unique").clicked() {
                            actions.push(Action::new("pattern.makeUnique", json!({ "clip": clip.clip.0 })));
                        }
                    }
                }
            },
        );

        // The rows.
        let grid = Rect::from_min_max(pos2(right.left(), tools.bottom() + 5.0), area.max);
        let rows = placed.iter().map(|c| c.row + 2).max().unwrap_or(0).clamp(MIN_ROWS, MAX_ROWS);
        let last = placed.iter().map(|c| c.start + c.length).fold(0.0, f64::max);
        let hovered = ui.rect_contains_pointer(grid);
        if hovered {
            let by = ui.input(|i| i.zoom_delta());
            state.zoom = (state.zoom * by).clamp(6.0, 160.0);
        }
        let (zoom, snap) = (state.zoom, state.snap.unwrap_or(bar));
        let visible_beats = f64::from((grid.width() - HEAD) / zoom);
        let beats = (last + 8.0 * bar).max(visible_beats);
        ui.scope_builder(egui::UiBuilder::new().max_rect(grid), |ui| {
            ui.set_clip_rect(grid.intersect(ui.clip_rect()));
            let size = vec2(HEAD + beats as f32 * zoom, RULER + rows as f32 * ROW);
            egui::ScrollArea::both().id_salt("playlist-rows").auto_shrink(false).show(ui, |ui| {
                let (all, surface) = ui.allocate_exact_size(size, Sense::click_and_drag());
                surface.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Playlist rows"));
                let view = ui.clip_rect();
                let body = Rect::from_min_max(pos2(view.left() + HEAD, view.top() + RULER), view.max);
                let (left, top) = (all.left() + HEAD, all.top() + RULER);
                let x = |beat: f64| left + beat as f32 * zoom;
                let y = |row: usize| top + row as f32 * ROW;
                let painter = ui.painter().with_clip_rect(body);
                let place_at = |p: egui::Pos2| (f64::from((p.x - left) / zoom).max(0.0), ((p.y - top) / ROW) as usize);
                let block = |row: usize, start: f64, length: f64| {
                    let size = vec2((length as f32 * zoom - 1.0).max(3.0), ROW - 3.0);
                    Rect::from_min_size(pos2(x(start) + 0.5, y(row) + 1.5), size)
                };

                let first = (f64::from((body.left() - left) / zoom) / bar).floor().max(0.0) as usize;
                let shown = (f64::from(body.width() / zoom) / bar).ceil() as usize + 1;
                for n in first..=first + shown {
                    let from = n as f64 * bar;
                    if n % 2 == 1 {
                        let band = Rect::from_x_y_ranges(x(from)..=x(from + bar), body.y_range());
                        painter.rect_filled(band, CornerRadius::ZERO, text.gamma_multiply(0.025));
                    }
                    painter.vline(x(from), body.y_range(), line(0.16));
                    if zoom >= 14.0 {
                        for b in 1..bar.ceil() as usize {
                            painter.vline(x(from + b as f64), body.y_range(), line(0.06));
                        }
                    }
                }
                for row in 0..=rows {
                    painter.hline(body.x_range(), y(row), line(0.12));
                }

                // Under the pointer: the block, else the empty place.
                let pointer = surface.hover_pos().or_else(|| surface.interact_pointer_pos());
                let inside = pointer.filter(|p| body.contains(*p));
                let under = inside.and_then(|p| placed.iter().find(|c| block(c.row, c.start, c.length).contains(p)));
                let snapped = |beat: f64| (beat / snap).floor() * snap;

                for c in &placed {
                    let Some(p) = patterns.get(c.pattern) else { continue };
                    let chosen = picked.is_some_and(|(_, clip)| clip == c.clip);
                    let dragged = state.drag.is_some_and(|(clip, _)| clip == c.clip);
                    let rect = block(c.row, c.start, c.length);
                    if rect.intersects(body) {
                        paint_block(&painter, rect, p, c.length, chosen, if dragged { 0.35 } else { 1.0 });
                    }
                }

                if surface.drag_started_by(egui::PointerButton::Primary)
                    && let Some(origin) = ui.input(|i| i.pointer.press_origin()).filter(|p| body.contains(*p))
                    && let Some(c) = placed.iter().find(|c| block(c.row, c.start, c.length).contains(origin))
                {
                    state.drag = Some((c.clip, place_at(origin).0 - c.start));
                }
                if let Some((clip, grab)) = state.drag {
                    let copy = ui.input(|i| i.modifiers.shift);
                    let moved = placed.iter().find(|c| c.clip == clip);
                    if let (Some(c), Some(at)) = (moved, ui.input(|i| i.pointer.latest_pos()))
                        && let Some(p) = patterns.get(c.pattern)
                    {
                        let (beat, row) = place_at(at);
                        let start = ((beat - grab) / snap).round().max(0.0) * snap;
                        // Let go outside the rows, nothing moves.
                        let ok = body.contains(at) && fits(&placed, (!copy).then_some(clip), row, start, c.length);
                        let rect = block(row, start, c.length);
                        paint_block(&painter, rect, p, c.length, false, 0.7);
                        let ring = if ok { accent_ink() } else { crate::kit::element::error_ink() };
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(3),
                            Stroke::new(2.0, ring),
                            egui::StrokeKind::Inside,
                        );
                        ui.ctx().set_cursor_icon(if ok { CursorIcon::Grabbing } else { CursorIcon::NotAllowed });
                        if surface.drag_stopped() && ok {
                            actions.push(if copy {
                                Action::new("pattern.place", json!({ "pattern": p.id.0, "start": start, "row": row }))
                            } else {
                                Action::new("pattern.move", json!({ "clip": clip.0, "start": start, "row": row }))
                            });
                        }
                    }
                    if surface.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                        state.drag = None;
                    }
                } else if let Some(c) = under {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    if surface.clicked()
                        && let Some(p) = patterns.get(c.pattern)
                    {
                        state.brush = Some(p.id);
                        let kept = picked.map(|(t, _)| t).filter(|t| p.played.contains(t));
                        open = kept.or_else(|| p.played.first().or(p.channels.first()).copied()).map(|t| (t, c.clip));
                        // Of a double click on a block just placed, the second press selects it.
                        edit = (surface.double_clicked() || surface.triple_clicked())
                            && picked.is_some_and(|(_, clip)| clip == c.clip);
                    }
                    if surface.secondary_clicked() {
                        let at = json!({ "start": c.start, "row": c.row });
                        actions.push(Action::new("pattern.unplace", at));
                    }
                } else if let (Some(at), Some(p)) = (inside, brush.and_then(|b| patterns.get(b))) {
                    let (beat, row) = place_at(at);
                    let start = snapped(beat);
                    if row < rows && fits(&placed, None, row, start, p.length) {
                        paint_block(&painter, block(row, start, p.length), p, p.length, false, 0.25);
                        if surface.clicked() {
                            let to = json!({ "pattern": p.id.0, "start": start, "row": row });
                            actions.push(Action::new("pattern.place", to));
                        }
                    }
                }

                if placed.is_empty() {
                    let words = if patterns.is_empty() {
                        "No patterns yet. Press New pattern."
                    } else {
                        "Click a row to place the chosen pattern."
                    };
                    painter.text(body.center(), Align2::CENTER_CENTER, words, FontId::proportional(14.0), hint_ink());
                }

                // The ruler and the rows' names stay as the rows scroll.
                let fill = ui.visuals().panel_fill;
                let ruler = Rect::from_min_max(pos2(body.left(), view.top()), pos2(view.right(), body.top()));
                let ruler_painter = ui.painter().with_clip_rect(ruler);
                ruler_painter.rect_filled(ruler, CornerRadius::ZERO, fill);
                let every = [1, 2, 4, 8, 16].into_iter().find(|e| *e as f32 * bar as f32 * zoom >= 34.0).unwrap_or(32);
                for n in (first..=first + shown).filter(|n| n % every == 0) {
                    let at = x(n as f64 * bar);
                    ruler_painter.vline(at, ruler.y_range(), line(0.2));
                    let font = FontId::proportional(12.0);
                    ruler_painter.text(
                        pos2(at + 4.0, ruler.center().y),
                        Align2::LEFT_CENTER,
                        n + 1,
                        font,
                        caption_ink(),
                    );
                }
                if surface.clicked()
                    && let Some(at) = surface.interact_pointer_pos().filter(|p| ruler.contains(*p))
                {
                    actions.push(Action::new("transport.setPosition", json!({ "beats": snapped(place_at(at).0) })));
                }
                let heads = Rect::from_min_max(pos2(view.left(), view.top()), pos2(body.left(), view.bottom()));
                let head_painter = ui.painter().with_clip_rect(heads);
                head_painter.rect_filled(heads, CornerRadius::ZERO, fill);
                let names = head_painter.with_clip_rect(Rect::from_min_max(pos2(heads.left(), body.top()), heads.max));
                for row in 0..rows {
                    let at = pos2(heads.left() + 8.0, y(row) + ROW / 2.0);
                    let words = format!("Row {}", row + 1);
                    names.text(at, Align2::LEFT_CENTER, words, FontId::proportional(12.0), caption_ink());
                    names.hline(heads.x_range(), y(row), line(0.12));
                }

                let at = x(if running { beat } else { start_beat });
                if at >= body.left() {
                    let over = ui.painter().with_clip_rect(Rect::from_min_max(ruler.min, body.max));
                    over.vline(at, ruler.top()..=body.bottom(), Stroke::new(1.5, accent_ink()));
                }
                if running {
                    ui.ctx().request_repaint();
                }
            });
        });

        self.playlist = Some(state);
        if let Some((track, clip)) = open {
            self.pick_placed(track, clip, edit);
        }
    }
}
