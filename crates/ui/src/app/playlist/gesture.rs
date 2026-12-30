// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pointer on the grid: what a press starts, how it follows the pointer and the one command
//! it runs when it is let go.

use egui::{Modifiers, PointerButton, Pos2, Rect, Response, Ui, pos2, vec2};

use super::*;

/// Points from a block's edge within which a drag resizes it.
const EDGE: f32 = 6.0;
/// Points the pointer travels before a press is a drag.
const SLOP: f32 = 4.0;
/// The finest step there is, used while snap is off.
const FINE: f64 = 1.0 / 64.0;
const SIXTEENTH: f64 = 0.25;
/// The most places one paint stroke adds (`pattern.placeMany`'s limit).
const PAINT_MAX: usize = 1024;

/// Where the grid's beat 0 and row 0 are on the screen.
#[derive(Clone, Copy)]
pub(super) struct Geo {
    pub left: f32,
    pub top: f32,
    pub zoom: f32,
}

impl Geo {
    pub fn x(&self, beat: f64) -> f32 {
        self.left + beat as f32 * self.zoom
    }

    pub fn y(&self, row: usize) -> f32 {
        self.top + row as f32 * ROW
    }

    pub fn beat(&self, x: f32) -> f64 {
        f64::from((x - self.left) / self.zoom).max(0.0)
    }

    pub fn row(&self, y: f32) -> usize {
        ((y - self.top) / ROW).floor().max(0.0) as usize
    }

    pub fn block(&self, row: usize, start: f64, length: f64) -> Rect {
        let size = vec2((length as f32 * self.zoom - 1.0).max(3.0), ROW - 3.0);
        Rect::from_min_size(pos2(self.x(start) + 0.5, self.y(row) + 1.5), size)
    }
}

/// The pointer in this frame.
pub(super) struct Pointer {
    pub pos: Option<Pos2>,
    pressed: Option<(PointerButton, Pos2)>,
    mods: Modifiers,
    primary_down: bool,
    primary_released: bool,
    secondary_down: bool,
    secondary_released: bool,
    /// Over the grid, with nothing in front of it.
    pub over: bool,
}

impl Pointer {
    pub fn read(ui: &Ui, surface: &Response) -> Self {
        let over = surface.contains_pointer() && !egui::Popup::is_any_open(ui.ctx());
        ui.input(|i| {
            let pressed = [PointerButton::Primary, PointerButton::Secondary]
                .into_iter()
                .find(|b| i.pointer.button_pressed(*b))
                .and_then(|b| Some((b, i.pointer.interact_pos()?)));
            Self {
                pos: i.pointer.latest_pos(),
                pressed: pressed.filter(|_| over),
                mods: i.modifiers,
                primary_down: i.pointer.button_down(PointerButton::Primary),
                primary_released: i.pointer.button_released(PointerButton::Primary),
                secondary_down: i.pointer.button_down(PointerButton::Secondary),
                secondary_released: i.pointer.button_released(PointerButton::Secondary),
                over,
            }
        })
    }
}

/// What the button held on the grid is doing.
#[derive(Clone, Debug)]
pub(super) enum Gesture {
    /// A new place of the current pattern follows the pointer.
    Place,
    /// A pattern dragged out of the picker.
    Drop {
        pattern: ContentId,
    },
    /// The places `clips` follow the pointer, `grabbed` leading them.
    Move {
        clips: Vec<ClipId>,
        grabbed: ClipId,
        from: Pos2,
        moved: bool,
        to: Option<Move>,
    },
    /// An edge of a place follows the pointer.
    Resize {
        clip: ClipId,
        at_start: bool,
        from: Pos2,
        start: f64,
        length: f64,
    },
    Paint {
        row: usize,
        first: f64,
        starts: Vec<f64>,
    },
    Delete {
        clips: Vec<ClipId>,
        last: Pos2,
    },
    Mute {
        clips: Vec<ClipId>,
        enabled: bool,
        last: Pos2,
    },
    Slip {
        clip: ClipId,
        from: Pos2,
        was: f64,
        offset: f64,
    },
    /// A rectangle over the grid, in beats and rows.
    Select {
        from: (f64, f32),
        to: (f64, f32),
        at: Pos2,
        base: Vec<ClipId>,
        on: Option<ClipId>,
    },
}

/// Where a moved selection lands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Move {
    pub beats: f64,
    pub rows: isize,
    pub copy: bool,
    /// Every place has room there.
    pub ok: bool,
}

/// What the view does after the pointer.
#[derive(Default)]
pub(super) struct Done {
    /// A place clicked without moving it.
    pub clicked: Option<ClipId>,
    /// The empty place a click would fill: row, start and whether it has room.
    pub ghost: Option<(ContentId, usize, f64)>,
    /// The pattern Draw and Paint place.
    pub current: Option<ContentId>,
}

fn snap_of(state: &Playlist, mods: Modifiers, bar: f64) -> f64 {
    let step = state.snap.beats(bar);
    if mods.alt || step <= 0.0 { FINE } else { step }
}

fn floor(beat: f64, step: f64) -> f64 {
    ((beat / step) + 1e-6).floor() * step
}

fn round(beat: f64, step: f64) -> f64 {
    (beat / step).round() * step
}

fn under<'a>(model: &'a Model, geo: &Geo, at: Pos2) -> Option<&'a Placed> {
    model.placed.iter().find(|c| geo.block(c.row, c.start, c.length).contains(at))
}

/// The places the segment from `a` to `b` crosses, added to `into`.
fn crossed(model: &Model, geo: &Geo, a: Pos2, b: Pos2, into: &mut Vec<ClipId>) {
    let steps = ((a.distance(b) / 4.0).ceil() as usize).clamp(1, 2000);
    for n in 0..=steps {
        let at = a + (b - a) * (n as f32 / steps as f32);
        if let Some(c) = under(model, geo, at)
            && !into.contains(&c.clip)
        {
            into.push(c.clip);
        }
    }
}

/// Which edge of the block `at` is on: `Some(true)` the start.
fn edge(rect: Rect, at: Pos2) -> Option<bool> {
    if rect.width() < 3.0 * EDGE {
        None
    } else if at.x <= rect.left() + EDGE {
        Some(true)
    } else if at.x >= rect.right() - EDGE {
        Some(false)
    } else {
        None
    }
}

/// Starts, follows and ends the gesture, and sets the pointer's shape.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    ui: &Ui,
    state: &mut Playlist,
    model: &Model,
    pointer: &Pointer,
    geo: &Geo,
    body: Rect,
    bar: f64,
    current: Option<ContentId>,
    actions: &mut Vec<Action>,
) -> Done {
    let mut done = Done::default();
    let step = snap_of(state, pointer.mods, bar);
    if state.gesture.is_none()
        && let Some((button, at)) = pointer.pressed
        && body.contains(at)
    {
        state.gesture = begin(state, model, pointer.mods, geo, at, button, step, current, actions);
    }

    if let Some(mut gesture) = state.gesture.take() {
        if let Some(at) = pointer.pos {
            follow(&mut gesture, state, model, pointer.mods, geo, body, at, step, current);
        }
        let secondary = matches!(gesture, Gesture::Delete { .. }) && pointer.secondary_down;
        if pointer.primary_down || secondary {
            state.gesture = Some(gesture);
        } else if pointer.primary_released || pointer.secondary_released {
            finish(gesture, state, model, pointer, geo, body, step, current, actions, &mut done);
        }
        ui.ctx().request_repaint();
    }

    done.current = current;
    let dropping = match state.gesture {
        Some(Gesture::Drop { pattern }) => Some(pattern),
        _ => None,
    };
    let placing = dropping.is_some() || matches!(state.gesture, Some(Gesture::Place));
    if (pointer.over || (dropping.is_some() && ui.rect_contains_pointer(body)))
        && let Some(at) = pointer.pos.filter(|p| body.contains(*p))
    {
        let hit = under(model, geo, at);
        let drawing = matches!(state.tool, Tool::Draw | Tool::Paint);
        let hovering = state.gesture.is_none() && drawing && hit.is_none() && !pointer.mods.command;
        if (hovering || placing)
            && let Some(p) = dropping.or(current).and_then(|id| model.patterns.iter().find(|p| p.id == id))
        {
            let (row, start) = (geo.row(at.y), floor(geo.beat(at.x), step));
            if model.fits(&[], row, start, p.length) {
                done.ghost = Some((p.id, row, start));
            }
        }
        ui.ctx().set_cursor_icon(cursor(state, geo, hit, at));
    }
    done
}

fn cursor(state: &Playlist, geo: &Geo, hit: Option<&Placed>, at: Pos2) -> CursorIcon {
    match &state.gesture {
        Some(Gesture::Move { to: Some(to), .. }) if to.ok => CursorIcon::Grabbing,
        Some(Gesture::Move { moved: true, .. }) => CursorIcon::NotAllowed,
        Some(Gesture::Resize { .. }) => CursorIcon::ResizeHorizontal,
        Some(Gesture::Slip { .. }) => CursorIcon::ResizeColumn,
        _ => match (state.tool, hit) {
            (Tool::Draw | Tool::Paint | Tool::Select, Some(c)) => {
                if edge(geo.block(c.row, c.start, c.length), at).is_some() {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::PointingHand
                }
            }
            (Tool::Slip, Some(_)) => CursorIcon::ResizeColumn,
            (Tool::Slice, Some(_)) => CursorIcon::VerticalText,
            (Tool::Delete | Tool::Mute, Some(_)) => CursorIcon::PointingHand,
            (Tool::Select, None) => CursorIcon::Crosshair,
            _ => CursorIcon::Default,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn begin(
    state: &mut Playlist,
    model: &Model,
    mods: Modifiers,
    geo: &Geo,
    at: Pos2,
    button: PointerButton,
    step: f64,
    current: Option<ContentId>,
    actions: &mut Vec<Action>,
) -> Option<Gesture> {
    let hit = under(model, geo, at).copied();
    if button == PointerButton::Secondary || state.tool == Tool::Delete {
        let clips = hit.iter().map(|c| c.clip).collect();
        return Some(Gesture::Delete { clips, last: at });
    }
    let point = (geo.beat(at.x), (at.y - geo.top) / ROW);
    if mods.command {
        let base = state.selected.clone();
        return Some(Gesture::Select { from: point, to: point, at, base, on: hit.map(|c| c.clip) });
    }
    // A press on one of the picked places keeps them together; any other leaves the pick.
    let group = |state: &Playlist, clip: ClipId| {
        if state.selected.contains(&clip) { state.selected.clone() } else { vec![clip] }
    };
    match (state.tool, hit) {
        (Tool::Draw | Tool::Paint | Tool::Select, Some(c)) => {
            let clips = group(state, c.clip);
            state.selected.clone_from(&clips);
            Some(match edge(geo.block(c.row, c.start, c.length), at) {
                Some(at_start) => {
                    Gesture::Resize { clip: c.clip, at_start, from: at, start: c.start, length: c.length }
                }
                None => Gesture::Move { clips, grabbed: c.clip, from: at, moved: false, to: None },
            })
        }
        (Tool::Select, None) => {
            state.selected.clear();
            Some(Gesture::Select { from: point, to: point, at, base: Vec::new(), on: None })
        }
        (Tool::Draw, None) => {
            state.selected.clear();
            current.map(|_| Gesture::Place)
        }
        (Tool::Paint, None) => {
            state.selected.clear();
            current?;
            Some(Gesture::Paint { row: geo.row(at.y), first: floor(geo.beat(at.x), step), starts: Vec::new() })
        }
        (Tool::Mute, Some(c)) => Some(Gesture::Mute { clips: group(state, c.clip), enabled: !c.enabled, last: at }),
        (Tool::Slip, Some(c)) => Some(Gesture::Slip { clip: c.clip, from: at, was: c.offset, offset: c.offset }),
        (Tool::Slice, Some(c)) => {
            // A snap with no line inside the block would never cut it: sixteenths then.
            let inside = floor(c.start, step) + step < c.end() - 1e-6;
            let step = if inside { step } else { SIXTEENTH.min(c.length / 2.0) };
            let cut = round(geo.beat(at.x), step);
            if cut > c.start + 1e-6 && cut < c.end() - 1e-6 {
                actions.push(Action::new("clip.split", json!({ "clip": c.clip.0, "at": cut })));
            }
            None
        }
        _ => None,
    }
}

/// The places a painted stroke adds, from `first` to the pointer's `beat`.
fn stroke(model: &Model, row: usize, first: f64, beat: f64, length: f64) -> Vec<f64> {
    if length <= 0.0 {
        return Vec::new();
    }
    let reach = ((beat - first) / length).floor() as i64;
    let max = PAINT_MAX as i64 - 1;
    let reach = reach.clamp(-max, max);
    (reach.min(0)..=reach.max(0))
        .map(|k| first + k as f64 * length)
        .filter(|s| *s >= 0.0 && model.fits(&[], row, *s, length))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn follow(
    gesture: &mut Gesture,
    state: &mut Playlist,
    model: &Model,
    mods: Modifiers,
    geo: &Geo,
    body: Rect,
    at: Pos2,
    step: f64,
    current: Option<ContentId>,
) {
    match gesture {
        Gesture::Move { clips, grabbed, from, moved, to } => {
            *moved |= from.distance(at) > SLOP;
            *to = None;
            if !*moved || !body.contains(at) {
                return;
            }
            let Some(lead) = model.place(*grabbed) else { return };
            let held: Vec<&Placed> = clips.iter().filter_map(|c| model.place(*c)).collect();
            let first = held.iter().map(|c| c.start).fold(lead.start, f64::min);
            let top = held.iter().map(|c| c.row).min().unwrap_or(lead.row);
            let bottom = held.iter().map(|c| c.row).max().unwrap_or(lead.row);
            // A drag straight up or down changes the row only: a start off the snap stays.
            let beats = if (at.x - from.x).abs() <= SLOP {
                0.0
            } else {
                (round(lead.start + geo.beat(at.x) - geo.beat(from.x), step) - lead.start).max(-first)
            };
            let rows = (geo.row(at.y) as isize - geo.row(from.y) as isize)
                .clamp(-(top as isize), (MAX_ROWS - 1).saturating_sub(bottom) as isize);
            let copy = mods.shift;
            let skip: &[ClipId] = if copy { &[] } else { clips };
            let ok =
                held.iter().all(|c| model.fits(skip, c.row.saturating_add_signed(rows), c.start + beats, c.length));
            *to = Some(Move { beats, rows, copy, ok });
        }
        Gesture::Resize { clip, at_start, from, start, length } => {
            let Some(c) = model.place(*clip) else { return };
            let by = geo.beat(at.x) - geo.beat(from.x);
            let others = || model.placed.iter().filter(|o| o.row == c.row && o.clip != c.clip);
            if (at.x - from.x).abs() <= SLOP {
                (*start, *length) = (c.start, c.length);
            } else if *at_start {
                let before = others().map(Placed::end).filter(|e| *e <= c.start + 1e-6).fold(0.0, f64::max);
                // A place that does not repeat cannot reach back past its pattern's start.
                let back = if c.repeat.is_some() { 0.0 } else { c.start - c.offset };
                let min = before.max(back).max(0.0);
                let max = (c.end() - step.min(c.length)).max(min);
                *start = round(c.start + by, step).clamp(min, max);
                *length = c.end() - *start;
            } else {
                let next = others().map(|o| o.start).filter(|s| *s >= c.end() - 1e-6).fold(f64::MAX, f64::min);
                let end = round(c.end() + by, step).max(c.start + step).min(next);
                *start = c.start;
                *length = end - c.start;
            }
        }
        Gesture::Paint { row, first, starts } => {
            if let Some(p) = current.and_then(|id| model.patterns.iter().find(|p| p.id == id)) {
                *starts = stroke(model, *row, *first, geo.beat(at.x), p.length);
            }
        }
        Gesture::Delete { clips, last } | Gesture::Mute { clips, last, .. } => {
            crossed(model, geo, *last, at, clips);
            *last = at;
        }
        Gesture::Slip { clip, from, was, offset } => {
            let Some(c) = model.place(*clip) else { return };
            let Some(p) = model.patterns.get(c.pattern) else { return };
            // A click slips nothing.
            if (at.x - from.x).abs() <= SLOP {
                *offset = *was;
                return;
            }
            // A snap as long as the pattern would leave one place to start at: sixteenths then.
            let step = if step < p.length { step } else { SIXTEENTH.min(p.length / 2.0) };
            // Dragging the contents right starts the place earlier in the pattern. The distance
            // dragged counts, also past the song's start, where no beat lies under the pointer.
            let by = round(f64::from((at.x - from.x) / geo.zoom), step);
            // An offset past the last step, left by a cut or a command, is not pulled back by a
            // drag that moves nothing.
            let last = (p.length - step).max(0.0);
            let last = if *was < p.length { last.max(*was) } else { last };
            *offset = (*was - by).clamp(0.0, last);
        }
        Gesture::Select { from, to, at: origin, base, on } => {
            *to = (geo.beat(at.x), (at.y - geo.top) / ROW);
            if origin.distance(at) <= SLOP {
                return;
            }
            *on = None;
            let beats = (from.0.min(to.0), from.0.max(to.0));
            let rows = (from.1.min(to.1), from.1.max(to.1));
            let inside = model.placed.iter().filter(|c| {
                let row = c.row as f32;
                c.start < beats.1 && c.end() > beats.0 && row < rows.1 && row + 1.0 > rows.0
            });
            state.selected.clone_from(base);
            for c in inside {
                if !state.selected.contains(&c.clip) {
                    state.selected.push(c.clip);
                }
            }
        }
        Gesture::Place | Gesture::Drop { .. } => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn finish(
    gesture: Gesture,
    state: &mut Playlist,
    model: &Model,
    pointer: &Pointer,
    geo: &Geo,
    body: Rect,
    step: f64,
    current: Option<ContentId>,
    actions: &mut Vec<Action>,
    done: &mut Done,
) {
    let inside = pointer.pos.filter(|p| body.contains(*p));
    match gesture {
        Gesture::Place | Gesture::Drop { .. } => {
            let dropped = if let Gesture::Drop { pattern } = gesture { Some(pattern) } else { current };
            let pattern = dropped.and_then(|id| model.patterns.iter().find(|p| p.id == id));
            if let (Some(at), Some(p)) = (inside, pattern) {
                let (row, start) = (geo.row(at.y), floor(geo.beat(at.x), step));
                if model.fits(&[], row, start, p.length) {
                    let to = json!({ "pattern": p.id.0, "start": start, "row": row });
                    actions.push(Action::new("pattern.place", to));
                }
            }
        }
        Gesture::Move { clips, grabbed, moved, to, .. } => {
            if !moved {
                state.selected = vec![grabbed];
                done.clicked = Some(grabbed);
            } else if let Some(to) = to
                && to.ok
                && (to.copy || to.beats != 0.0 || to.rows != 0)
            {
                let params = json!({ "beats": to.beats, "rows": to.rows, "copy": to.copy });
                actions.push(on_places("pattern.moveMany", &clips, params));
            }
        }
        Gesture::Resize { clip, at_start, start, length, .. } => {
            let Some(c) = model.place(clip) else { return };
            if (start - c.start).abs() < 1e-9 && (length - c.length).abs() < 1e-9 {
                done.clicked = Some(clip);
            } else if at_start {
                let params = json!({ "clip": clip.0, "start": start, "stack": true });
                actions.push(Action::new("clip.trim", params));
            } else {
                actions.push(Action::new("clip.setLength", json!({ "clip": clip.0, "length": length })));
            }
        }
        Gesture::Paint { row, starts, .. } => {
            if let (false, Some(pattern)) = (starts.is_empty(), current) {
                let params = json!({ "pattern": pattern.0, "starts": starts, "row": row });
                actions.push(Action::new("pattern.placeMany", params));
            }
        }
        Gesture::Delete { clips, .. } => {
            if !clips.is_empty() {
                state.selected.retain(|c| !clips.contains(c));
                actions.push(on_places("pattern.remove", &clips, json!({})));
            }
        }
        Gesture::Mute { clips, enabled, .. } => {
            actions.push(on_places("pattern.setEnabled", &clips, json!({ "enabled": enabled })));
        }
        Gesture::Slip { clip, was, offset, .. } => {
            if (offset - was).abs() > 1e-9 {
                actions.push(Action::new("pattern.slip", json!({ "clip": clip.0, "offset": offset })));
            }
        }
        Gesture::Select { on, .. } => {
            // A click, not a rectangle: the place under it joins or leaves the pick.
            if let Some(clip) = on {
                match state.selected.iter().position(|c| *c == clip) {
                    Some(at) => {
                        state.selected.remove(at);
                    }
                    None => state.selected.push(clip),
                }
            }
        }
    }
}

/// The ruler held: the song position goes where the pointer is.
pub(super) fn scrub(
    pointer: &Pointer,
    state: &mut Option<f64>,
    held: &mut bool,
    geo: &Geo,
    ruler: Rect,
    step: f64,
) -> Option<f64> {
    if pointer.pressed.is_some_and(|(b, at)| b == PointerButton::Primary && ruler.contains(at)) {
        *held = true;
        *state = None;
    }
    if !*held {
        return None;
    }
    if !pointer.primary_down {
        *held = false;
    }
    let beat = floor(geo.beat(pointer.pos?.x), step);
    (state.replace(beat) != Some(beat)).then_some(beat)
}
