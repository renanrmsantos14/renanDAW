// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Playlist: free rows that belong to no track, with patterns placed on them; a double click
//! on a placed pattern opens it in the Piano Roll. Everything it does is a command: a gesture
//! shows its result while the button is down ([`gesture`]) and runs one command when it is let go,
//! so one gesture is one undo step.

mod draw;
mod gesture;
mod panels;

use egui::{CornerRadius, CursorIcon, Key, Modifiers, PointerButton, Sense, Stroke, StrokeKind, pos2, vec2};
use renandaw_engine::model::{ContentId, LaneData, LoopRange, Project, TrackId};

use super::*;
use crate::kit::element;
use gesture::{Geo, Gesture, Pointer};

const HEAD: f32 = 104.0;
const RULER: f32 = 24.0;
const ROW: f32 = 44.0;
/// Rows always there; one empty row follows the last one in use.
const MIN_ROWS: usize = 8;
const MAX_ROWS: usize = 64;
const ZOOM: (f32, f32) = (6.0, 160.0);

/// What the pointer does on the grid, each with its letter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    Draw,
    Paint,
    Delete,
    Mute,
    Slip,
    Slice,
    Select,
}

impl Tool {
    const ALL: [(Self, &'static str, Key, &'static str); 7] = [
        (Self::Draw, "Draw", Key::P, "P"),
        (Self::Paint, "Paint", Key::B, "B"),
        (Self::Delete, "Delete", Key::D, "D"),
        (Self::Mute, "Mute", Key::T, "T"),
        (Self::Slip, "Slip", Key::S, "S"),
        (Self::Slice, "Slice", Key::C, "C"),
        (Self::Select, "Select", Key::E, "E"),
    ];
}

/// The beats a placed, moved or resized pattern lands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Snap {
    #[default]
    Bar,
    Beat,
    Step,
    None,
}

impl Snap {
    const ALL: [(Self, &'static str); 4] =
        [(Self::Bar, "Bar"), (Self::Beat, "Beat"), (Self::Step, "Step"), (Self::None, "None")];

    fn name(self) -> &'static str {
        Self::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }

    /// The beats of one snap; 0 is no snap.
    fn beats(self, bar: f64) -> f64 {
        match self {
            Self::Bar => bar,
            Self::Beat => 1.0,
            Self::Step => 0.25,
            Self::None => 0.0,
        }
    }
}

pub(super) struct Playlist {
    /// Points per beat.
    zoom: f32,
    snap: Snap,
    tool: Tool,
    /// The places picked together, which move and are deleted as one.
    selected: Vec<ClipId>,
    gesture: Option<Gesture>,
    /// The rows' scroll, as last drawn, and the one a zoom at the pointer asks for.
    scroll_x: f32,
    scroll_to: Option<f32>,
    /// The row being renamed: its number, the draft and whether the field asks for the keys.
    renaming: Option<(usize, String, bool)>,
    /// The ruler is held, and the song position follows the pointer.
    scrubbing: bool,
    scrubbed: Option<f64>,
}

impl Default for Playlist {
    fn default() -> Self {
        Self {
            zoom: 24.0,
            snap: Snap::Bar,
            tool: Tool::Draw,
            selected: Vec::new(),
            gesture: None,
            scroll_x: 0.0,
            scroll_to: None,
            renaming: None,
            scrubbing: false,
            scrubbed: None,
        }
    }
}

struct Pattern {
    id: ContentId,
    name: String,
    length: f64,
    fill: egui::Color32,
    channels: Vec<TrackId>,
    /// The channels with notes.
    played: Vec<TrackId>,
    /// Each note: its beat, its length, and how high it sits, 0 … 1.
    notes: Vec<(f64, f64, f32)>,
    uses: usize,
}

/// A placed pattern as the grid shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    clip: ClipId,
    /// Index in the patterns.
    pattern: usize,
    row: usize,
    start: f64,
    length: f64,
    /// The pattern's beat the place starts playing at.
    offset: f64,
    repeat: Option<LoopRange>,
    enabled: bool,
}

impl Placed {
    fn end(&self) -> f64 {
        self.start + self.length
    }
}

/// A free row: its name and whether it sounds (`None` while it has no pattern).
struct Row {
    name: String,
    on: Option<bool>,
}

struct Model {
    patterns: Vec<Pattern>,
    placed: Vec<Placed>,
    /// The rows that are lanes already.
    rows: Vec<Row>,
}

impl Model {
    fn of(project: &Project) -> Self {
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
                let has =
                    |l: &&renandaw_engine::model::ContentLane| matches!(&l.data, LaneData::Notes(n) if !n.is_empty());
                Pattern {
                    played: c.lanes.iter().filter(has).filter_map(|l| l.target).collect(),
                    id: c.id,
                    name: c.name.clone(),
                    length: c.length,
                    fill: pattern_bar::pattern_color(index),
                    channels: c.lanes.iter().filter_map(|l| l.target).collect(),
                    notes,
                    uses: 0,
                }
            })
            .collect();
        let mut placed = Vec::new();
        let mut rows = Vec::new();
        for (row, lane) in project.arrangement.lanes.iter().filter(|l| l.track.is_none()).enumerate() {
            let before = placed.len();
            for clip in &lane.clips {
                let Some(pattern) = patterns.iter().position(|p| p.id == clip.content) else { continue };
                if let Some(p) = patterns.get_mut(pattern) {
                    p.uses += 1;
                }
                placed.push(Placed {
                    clip: clip.id,
                    pattern,
                    row,
                    start: clip.start,
                    length: clip.length,
                    offset: clip.offset,
                    repeat: clip.loop_range,
                    enabled: clip.enabled,
                });
            }
            let here = placed.get(before..).unwrap_or_default();
            let on = (!here.is_empty()).then(|| here.iter().any(|c| c.enabled));
            rows.push(Row { name: lane.name.clone(), on });
        }
        Self { patterns, placed, rows }
    }

    fn row_name(&self, row: usize) -> String {
        self.rows.get(row).map_or_else(|| format!("Row {}", row + 1), |r| r.name.clone())
    }

    fn pattern(&self, id: ContentId) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    fn place(&self, clip: ClipId) -> Option<&Placed> {
        self.placed.iter().find(|c| c.clip == clip)
    }

    /// Whether `length` beats from `start` on `row` are empty, the places of `skip` aside.
    fn fits(&self, skip: &[ClipId], row: usize, start: f64, length: f64) -> bool {
        row < MAX_ROWS
            && !self.placed.iter().any(|c| {
                !skip.contains(&c.clip) && c.row == row && c.start < start + length - 1e-9 && start < c.end() - 1e-9
            })
    }
}

/// A command on the places `clips`, named as the Playlist's commands name them.
fn on_places(id: &'static str, clips: &[ClipId], mut params: serde_json::Value) -> Action {
    params["clips"] = json!(clips.iter().map(|c| json!({ "clip": c.0 })).collect::<Vec<_>>());
    Action::new(id, params)
}

impl App {
    /// Selects the placed pattern `clip` on its channel `track`, which an open Piano Roll then
    /// shows; `edit` opens the Piano Roll on it, with the keys.
    fn pick_placed(&mut self, track: TrackId, clip: ClipId, edit: bool) {
        self.arrangement.select_one(track);
        self.arrangement.select_clip(track, clip);
        self.arrangement.clip_opened |= edit;
    }

    /// Takes the selected places off their rows, as a right click on each does.
    pub(super) fn unplace_selected(&mut self) -> Option<Action> {
        // Never blocks out of sight.
        if !self.window_open(WindowKind::Playlist) {
            return None;
        }
        let model = Model::of(self.session()?.project());
        let mut clips = std::mem::take(&mut self.playlist.get_or_insert_default().selected);
        clips.retain(|c| model.place(*c).is_some());
        if clips.is_empty() {
            return None;
        }
        self.arrangement.clear_selected_clip();
        Some(on_places("pattern.remove", &clips, json!({})))
    }

    /// The tool letters and Escape, while the Playlist has the keys and they play no notes.
    /// Called before the key map, so that the letters are the tools' and not a shortcut's.
    pub(super) fn playlist_keys(&mut self, ui: &egui::Ui) {
        if self.active_window() != Some(WindowKind::Playlist)
            || self.typing.on
            || self.piano_roll.focused
            || ui.ctx().egui_wants_keyboard_input()
        {
            return;
        }
        let Some(state) = self.playlist.as_mut() else { return };
        // An open menu keeps its Escape.
        let busy = (state.gesture.is_some() || !state.selected.is_empty()) && !egui::Popup::is_any_open(ui.ctx());
        let mut deselected = false;
        ui.input_mut(|i| {
            if i.modifiers.any() {
                return;
            }
            for (tool, _, key, _) in Tool::ALL {
                if i.consume_key(Modifiers::NONE, key) {
                    state.tool = tool;
                }
            }
            if busy && i.consume_key(Modifiers::NONE, Key::Escape) && state.gesture.take().is_none() {
                state.selected.clear();
                deselected = true;
            }
        });
        if deselected {
            self.arrangement.clear_selected_clip();
        }
    }

    pub(super) fn playlist_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Some(mut state) = self.playlist.take() else { return };
        let new_pattern = self.new_pattern_action();
        let header = self.workspace.header_slot.unwrap_or(Rect::NOTHING);
        let Some(session) = self.session() else {
            self.playlist = Some(state);
            return;
        };
        let project = session.project();
        let bar = project.transport.time_signature.bar_beats();
        let model = Model::of(project);
        let markers: Vec<(f64, String)> =
            project.arrangement.markers.iter().map(|m| (m.beat, m.name.clone())).collect();
        // In Pattern mode the transport's beats are places inside the pattern, not on the Playlist.
        let in_song = session.playing_pattern().is_none();
        let monitor = session.player().map(|p| p.monitor()).filter(|_| in_song);
        let (running, beat, start_beat) =
            monitor.map_or((false, 0.0, 0.0), |m| (m.running(), m.beat(), m.start_beat()));
        let picked = self.arrangement.selected_clip();
        // The channels of the pattern being edited, by name.
        let edited = picked.and_then(|(track, clip)| Some((track, *model.place(clip)?)));
        let channels: Vec<(TrackId, String)> = edited
            .and_then(|(_, clip)| model.patterns.get(clip.pattern))
            .map(|p| p.channels.iter().map(|t| (*t, project.shown_track_name(*t))).collect())
            .unwrap_or_default();
        // The current pattern is the one Draw and Paint put on an empty place.
        let mut current = self.workspace.patterns.current(project);
        state.selected.retain(|c| model.place(*c).is_some());
        let mut open: Option<(TrackId, ClipId)> = None;
        let mut edit = false;
        let mut needs_song = false;

        let area = ui.max_rect();
        let rule = Stroke::new(1.0, element::PLAYLIST_GRID.enter().color());
        let side = panels::picker_width(area.width());
        let picker = Rect::from_min_size(area.min, vec2(side, area.height()));
        panels::picker(ui, picker, &model, new_pattern, &mut current, &mut state, actions);
        ui.painter().vline(picker.right(), area.y_range(), rule);

        let grid = Rect::from_min_max(pos2(picker.right() + 1.0, area.top()), area.max);
        panels::Toolbar {
            state: &mut state,
            edited,
            current,
            model: &model,
            channels: &channels,
            open: &mut open,
            actions,
        }
        .show(ui, header);

        // The rows.
        let fill = ((grid.height() - RULER) / ROW).ceil().max(0.0) as usize;
        let used = model.placed.iter().map(|c| c.row + 2).max().unwrap_or(0);
        let rows = used.max(fill).clamp(MIN_ROWS, MAX_ROWS);
        let end = model.placed.iter().map(Placed::end).fold(0.0, f64::max);
        if ui.rect_contains_pointer(grid) {
            let by = ui.input(|i| i.zoom_delta());
            let zoom = (state.zoom * by).clamp(ZOOM.0, ZOOM.1);
            if zoom != state.zoom
                && let Some(at) = ui.input(|i| i.pointer.hover_pos())
            {
                // The beat under the pointer stays there.
                let from = (at.x - grid.left() - HEAD).max(0.0);
                state.scroll_to = Some(((state.scroll_x + from) / state.zoom * zoom - from).max(0.0));
                state.zoom = zoom;
            }
        }
        let zoom = state.zoom;
        let visible_beats = f64::from((grid.width() - HEAD).max(0.0) / zoom);
        let beats = (end + 8.0 * bar).max(visible_beats);
        ui.scope_builder(egui::UiBuilder::new().max_rect(grid), |ui| {
            ui.set_clip_rect(grid.intersect(ui.clip_rect()));
            let size = vec2(HEAD + beats as f32 * zoom, RULER + rows as f32 * ROW);
            let mut scroll = egui::ScrollArea::both().id_salt("playlist-rows").auto_shrink(false);
            if let Some(x) = state.scroll_to.take() {
                scroll = scroll.horizontal_scroll_offset(x);
            }
            let out = scroll.show(ui, |ui| {
                let (all, surface) = ui.allocate_exact_size(size, Sense::click_and_drag());
                surface.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Playlist rows"));
                let view = ui.clip_rect();
                let body = Rect::from_min_max(pos2(view.left() + HEAD, view.top() + RULER), view.max);
                let geo = Geo { left: all.left() + HEAD, top: all.top() + RULER, zoom };

                let pointer = Pointer::read(ui, &surface);
                let done = gesture::update(ui, &mut state, &model, &pointer, &geo, body, bar, current, actions);
                if let Some(clip) = done.clicked
                    && let Some(c) = model.place(clip)
                    && let Some(p) = model.patterns.get(c.pattern)
                {
                    current = Some(p.id);
                    let kept = picked.map(|(t, _)| t).filter(|t| p.played.contains(t));
                    open = kept.or_else(|| p.played.first().or(p.channels.first()).copied()).map(|t| (t, clip));
                    // Of a double click on a block just placed, the second press selects it.
                    edit = (surface.double_clicked() || surface.triple_clicked())
                        && picked.is_some_and(|(_, was)| was == clip);
                }

                let ruler = Rect::from_min_max(pos2(body.left(), view.top()), pos2(view.right(), body.top()));
                let step = state.snap.beats(bar).max(1.0 / 64.0);
                if let Some(to) = gesture::scrub(&pointer, &mut state.scrubbed, &mut state.scrubbing, &geo, ruler, step)
                {
                    if in_song {
                        actions.push(Action::new("transport.setPosition", json!({ "beats": to })));
                    } else {
                        needs_song = true;
                    }
                }
                let mut renaming = state.renaming.take();
                let scene = draw::Scene {
                    model: &model,
                    state: &state,
                    done: &done,
                    geo,
                    view,
                    body,
                    rows,
                    bar,
                    end,
                    playhead: in_song.then_some(if running { beat } else { start_beat }),
                    sounding: running.then_some(beat),
                    markers: &markers,
                };
                draw::grid(ui, &scene);
                draw::places(ui, &scene);
                draw::ruler(ui, &scene);
                draw::heads(ui, &scene, &mut renaming, actions);
                state.renaming = renaming;
                if running {
                    crate::kit::motion::next_frame(ui.ctx());
                }
            });
            state.scroll_x = out.state.clamped_offset().x;
        });

        self.workspace.patterns.picked = current;
        self.playlist = Some(state);
        if needs_song {
            self.status = Status::Hint("Switch to Song to move the playhead on the Playlist".into());
        }
        if let Some((track, clip)) = open {
            self.pick_placed(track, clip, edit);
        }
    }
}
