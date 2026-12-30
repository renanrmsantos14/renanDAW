// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `pattern.*` commands. A pattern is a [`ClipContent`] whose lanes each
//! name a track; it is placed on free arrangement lanes (`track: None`).

use super::*;
use renandaw_model::{ContentId, ContentLane, Note, Notes};
use std::collections::{HashMap, HashSet};

/// Beats of one step: a sixteenth.
const STEP: f64 = 0.25;

const PATTERN: Param = param("pattern", ParamType::Integer, "the pattern's id, from pattern.list");
const ROW: Param = optional("row", ParamType::Integer, "which free playlist row, from 0 (default 0)");

const fn spec(
    id: &'static str,
    label: &'static str,
    params: &'static [Param],
    kind: CommandKind,
    run: fn(&mut Session, &Value) -> Result<Value, CommandError>,
) -> CommandSpec {
    CommandSpec { id, label, params, kind, run, policy: Policy::DEFAULT }
}

pub(super) static COMMANDS: &[CommandSpec] = &[
    spec(
        "pattern.list",
        "List the patterns, their channels, steps and places; note.* commands read and change a channel's notes, given the pattern (or a place's clip id) and the channel's track",
        &[],
        CommandKind::READ,
        list,
    ),
    spec(
        "pattern.create",
        "Make a pattern that drives several tracks",
        &[
            param("tracks", ParamType::Tracks, "the tracks it plays, its channels"),
            optional("name", ParamType::Text, "its name (default \"Pattern n\")"),
            optional("steps", ParamType::Integer, "how many sixteenths long, 1 … 256 (default 16)"),
        ],
        CommandKind::EDIT,
        create,
    ),
    CommandSpec {
        id: "pattern.rename",
        label: "Rename a pattern, placed on the Playlist or not; every place shows the new name",
        params: &[PATTERN, param("name", ParamType::Text, "its new name, not empty")],
        kind: CommandKind::EDIT,
        run: rename,
        policy: Policy::UNHEARD,
    },
    CommandSpec {
        id: "pattern.setLength",
        label: "Set how long a pattern is, in sixteenths, for all its channels. Notes past a shorter end are kept, as clip.setLength keeps them, and a longer length brings them back. A place that plays the whole pattern follows the new length, growing no further than the next pattern on its row; a place trimmed or stretched by hand keeps its length",
        params: &[
            PATTERN,
            param("steps", ParamType::Integer, "how many sixteenths long, 1 … 256"),
            crate::commands::GESTURE,
        ],
        kind: CommandKind::EDIT,
        run: set_length,
        // Each length of a drag is set on the places as they were before it: one passed on the way
        // may equal a trimmed place's, which would follow the pattern from there on.
        policy: Policy::replacing(&["steps"]),
    },
    spec(
        "pattern.setStep",
        "Switch one step of one channel on or off",
        &[
            PATTERN,
            TRACK,
            param("step", ParamType::Integer, "the sixteenth, from 0"),
            param("on", ParamType::Bool, "true puts a note there beside those of other keys, false clears the step"),
            optional("key", ParamType::Integer, "the MIDI key (default 60)"),
            optional("velocity", ParamType::Number, "0 … 1 (default 0.8)"),
            crate::commands::GESTURE,
        ],
        CommandKind::EDIT,
        set_step,
    ),
    spec(
        "pattern.place",
        "Place a pattern on a free playlist row; every copy plays the same pattern",
        &[PATTERN, param("start", ParamType::Number, "where, in beats"), ROW],
        CommandKind::EDIT,
        place,
    ),
    spec(
        "pattern.unplace",
        "Take the pattern at a beat off a free playlist row",
        &[param("start", ParamType::Number, "a beat it covers"), ROW],
        CommandKind::EDIT,
        unplace,
    ),
    spec(
        "pattern.move",
        "Move a placed pattern to another beat or free playlist row",
        &[CLIP, param("start", ParamType::Number, "where, in beats"), ROW],
        CommandKind::EDIT,
        move_clip,
    ),
    spec(
        "pattern.makeUnique",
        "Give one placed pattern its own copy, so editing it leaves the others alone",
        &[CLIP],
        CommandKind::EDIT,
        make_unique,
    ),
    spec(
        "pattern.setEnabled",
        "Mute or unmute placed patterns: a muted place stays where it is and plays nothing, the pattern's other places still play; one undo step",
        &[
            param(
                "clips",
                ParamType::Clips,
                "the placed patterns, each { \"clip\": id } with the clip id from pattern.list; at least one",
            ),
            param("enabled", ParamType::Bool, "true plays them, false mutes them"),
        ],
        CommandKind::EDIT,
        set_enabled,
    ),
    spec(
        "pattern.placeMany",
        "Place a pattern several times on one Playlist row, in one undo step; nothing is placed when any place is taken",
        &[PATTERN, param("starts", ParamType::Numbers, "the beats the places start at"), ROW],
        CommandKind::EDIT,
        place_many,
    ),
    spec(
        "pattern.moveMany",
        "Move or copy placed patterns together on the Playlist, by the same number of beats and rows, in one undo step; each keeps its length, offset, color and mute. Nothing changes when any would not fit",
        &[
            param("clips", ParamType::Clips, "the placed patterns, each { \"clip\": id }, from pattern.list"),
            param("beats", ParamType::Number, "how many beats to move, negative to the left"),
            param("rows", ParamType::Integer, "how many rows to move, negative upwards"),
            optional("copy", ParamType::Bool, "leave the originals and place copies (default false)"),
        ],
        CommandKind::EDIT,
        move_many,
    ),
    spec(
        "pattern.remove",
        "Take placed patterns off the Playlist, in one undo step; the patterns themselves stay",
        &[param("clips", ParamType::Clips, "the placed patterns, each { \"clip\": id }, from pattern.list")],
        CommandKind::EDIT,
        remove,
    ),
    spec(
        "pattern.slip",
        "Slide what a placed pattern plays inside it: it keeps its start and length and plays the pattern from another beat",
        &[
            CLIP,
            param(
                "offset",
                ParamType::Number,
                "the pattern's beat the place starts playing at, from 0, less than the pattern's length",
            ),
        ],
        CommandKind::EDIT,
        slip,
    ),
];

const CLIP: Param = param("clip", ParamType::Integer, "the placed pattern's clip id, from pattern.list");

/// The tracks a pattern clip on a free lane plays; empty for any other clip.
pub(crate) fn free_clip_tracks(p: &Project, id: ClipId) -> Vec<TrackId> {
    let Some((lane, index)) = free_clip(p, id) else { return Vec::new() };
    let clip = p.arrangement.lanes.get(lane).and_then(|l| l.clips.get(index));
    let content = clip.and_then(|c| p.content(c.content));
    content.map_or_else(Vec::new, |c| c.lanes.iter().filter_map(|l| l.target).collect())
}

/// The lane and index of the clip `id` when it is on a free lane.
fn free_clip(p: &Project, id: ClipId) -> Option<(usize, usize)> {
    p.arrangement
        .lanes
        .iter()
        .enumerate()
        .filter(|(_, l)| l.track.is_none())
        .find_map(|(lane, l)| Some((lane, l.clips.iter().position(|c| c.id == id)?)))
}

fn placed(p: &Project, params: &Value) -> Result<(usize, usize), CommandError> {
    let id = Args::new(params).index("clip", "from pattern.list")?;
    let clip = u32::try_from(id).ok().and_then(|id| free_clip(p, ClipId(id)));
    clip.ok_or_else(|| format!("no placed pattern has clip id {id}").into())
}

fn move_clip(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let start = start_beat(&args)?;
    let row = args.opt_index("row", "a free row")?.unwrap_or(0);
    let p = &mut session.project;
    let (from, index) = placed(p, params)?;
    let to = free_row(p, row)?;
    let missing = "the pattern is missing";
    let mut clip = p.arrangement.lanes.get(from).and_then(|l| l.clips.get(index)).cloned().ok_or(missing)?;
    let clips = &p.arrangement.lanes.get(to).ok_or("the row is missing")?.clips;
    check_free(clips, Some(clip.id), start, clip.length)?;
    clip.start = start;
    let id = clip.id;
    p.arrangement.lanes.get_mut(from).ok_or(missing)?.clips.remove(index);
    let clips = &mut p.arrangement.lanes.get_mut(to).ok_or("the row is missing")?.clips;
    clips.push(clip);
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(json!({ "clip": id.0, "row": row, "start": start }))
}

fn make_unique(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let p = &mut session.project;
    let (lane, index) = placed(p, params)?;
    let id = new_content_id(p)?;
    let missing = "the pattern is missing";
    let from = p.arrangement.lanes.get(lane).and_then(|l| l.clips.get(index)).ok_or(missing)?.content;
    let mut content = p.content(from).cloned().ok_or(missing)?;
    content.id = id;
    content.name = next_name(p);
    let name = content.name.clone();
    p.contents.push(content);
    p.arrangement.lanes.get_mut(lane).and_then(|l| l.clips.get_mut(index)).ok_or(missing)?.content = id;
    Ok(json!({ "pattern": id.0, "name": name }))
}

/// The placed patterns `clips` names: arrangement clips on a free lane, or playing a pattern on a
/// track's lane. In the order given, each once.
fn placed_list(p: &Project, params: &Value) -> Result<Vec<ClipId>, CommandError> {
    let shape = "each of clips is { \"clip\": id }";
    let list = Args::new(params).value("clips").and_then(Value::as_array).ok_or(shape)?;
    let places: HashSet<ClipId> = p
        .arrangement
        .lanes
        .iter()
        .flat_map(|l| l.clips.iter().map(move |c| (l.track, c)))
        .filter(|(track, c)| track.is_none() || p.content(c.content).is_some_and(ClipContent::is_pattern))
        .map(|(_, c)| c.id)
        .collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for entry in list {
        let value = entry.as_object().filter(|e| e.len() == 1).and_then(|e| e.get("clip")).ok_or(shape)?;
        let id = clip_param(p, value)?;
        if !places.contains(&id) {
            return Err(format!("clip {id} is not a placed pattern").into());
        }
        if seen.insert(id) {
            out.push(id);
        }
    }
    if out.is_empty() {
        return Err("clips must name at least one clip".into());
    }
    Ok(out)
}

fn set_enabled(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let enabled = Args::new(params).bool("enabled")?;
    let ids = placed_list(&session.project, params)?;
    let wanted: HashSet<ClipId> = ids.iter().copied().collect();
    for lane in &mut session.project.arrangement.lanes {
        for clip in lane.clips.iter_mut().filter(|c| wanted.contains(&c.id)) {
            clip.enabled = enabled;
        }
    }
    let ids: Vec<u32> = ids.iter().map(|id| id.0).collect();
    Ok(json!({ "enabled": enabled, "clips": ids }))
}

/// The placed patterns `clips` names, each with its free row.
fn rows_of(p: &Project, params: &Value) -> Result<Vec<(usize, Clip)>, CommandError> {
    let ids = placed_list(p, params)?;
    let rows = p.arrangement.lanes.iter().filter(|l| l.track.is_none()).enumerate();
    let at: HashMap<ClipId, (usize, &Clip)> =
        rows.flat_map(|(row, l)| l.clips.iter().map(move |c| (c.id, (row, c)))).collect();
    ids.iter()
        .map(|id| {
            let (row, clip) = at.get(id).ok_or("clips names placed patterns, from pattern.list")?;
            Ok((*row, (*clip).clone()))
        })
        .collect()
}

/// The clips of free row `row`, empty while the row is not used yet.
fn row_clips(p: &Project, row: usize) -> &[Clip] {
    let mut rows = p.arrangement.lanes.iter().filter(|l| l.track.is_none());
    rows.nth(row).map_or(&[], |l| &l.clips)
}

/// Puts `clip` on free row `row`, in the order of the starts.
fn put(p: &mut Project, row: usize, clip: Clip) -> Result<(), CommandError> {
    let lane = free_row(p, row)?;
    let clips = &mut p.arrangement.lanes.get_mut(lane).ok_or("the row is missing")?.clips;
    clips.push(clip);
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(())
}

/// Takes the places `ids` off their rows.
fn take(p: &mut Project, ids: &HashSet<ClipId>) {
    for lane in p.arrangement.lanes.iter_mut().filter(|l| l.track.is_none()) {
        lane.clips.retain(|c| !ids.contains(&c.id));
    }
}

/// Refuses `places`, each a row, a start and a length, when one meets another or a clip of its row
/// that `skip` does not name.
fn check_places(p: &Project, places: &[(usize, f64, f64)], skip: &HashSet<ClipId>) -> Result<(), CommandError> {
    let meet = |a: f64, al: f64, b: f64, bl: f64| a < b + bl - 1e-9 && b < a + al - 1e-9;
    for (at, &(row, start, length)) in places.iter().enumerate() {
        if row > 63 {
            return Err("row must be 0 to 63".into());
        }
        if !(0.0..=MAX_START_BEAT).contains(&start) {
            return Err(format!("start must be between 0 and {MAX_START_BEAT}, got {start}").into());
        }
        let taken = row_clips(p, row).iter().any(|c| !skip.contains(&c.id) && meet(c.start, c.length, start, length));
        let others = places.get(..at).unwrap_or_default();
        if taken || others.iter().any(|&(r, s, l)| r == row && meet(s, l, start, length)) {
            return Err("another pattern is there already".into());
        }
    }
    Ok(())
}

fn place_many(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let row = args.opt_index("row", "a free row")?.unwrap_or(0);
    let starts = args.value("starts").and_then(Value::as_array).ok_or("starts must be a list of beats")?;
    if starts.len() > 1024 {
        return Err("starts holds at most 1024 beats".into());
    }
    let p = &mut session.project;
    let index = pattern_index(p, params)?;
    let (content, length): (ContentId, f64) =
        p.contents.get(index).map(|c| (c.id, c.length)).ok_or("the pattern is missing")?;
    let places: Vec<(usize, f64, f64)> = starts
        .iter()
        .map(|v| v.as_f64().map(|start| (row, start, length)).ok_or("starts must be a list of beats"))
        .collect::<Result<_, _>>()?;
    check_places(p, &places, &HashSet::new())?;
    let mut made = Vec::with_capacity(places.len());
    for (row, start, length) in places {
        let id = p.new_clip_id()?;
        put(p, row, Clip { id, ..Clip::new(content, start, length) })?;
        made.push(id.0);
    }
    Ok(json!({ "row": row, "clips": made }))
}

fn move_many(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let beats = args.f64("beats")?;
    let rows = args.value("rows").and_then(Value::as_i64).ok_or("rows must be a whole number")?;
    let copy = args.value("copy").map(|_| args.bool("copy")).transpose()?.unwrap_or(false);
    let p = &mut session.project;
    let found = rows_of(p, params)?;
    let mut places = Vec::with_capacity(found.len());
    for (row, clip) in &found {
        let row = i64::try_from(*row).ok().and_then(|r| r.checked_add(rows)).and_then(|r| usize::try_from(r).ok());
        places.push((row.ok_or("row must be 0 to 63")?, clip.start + beats, clip.length));
    }
    let leaving: HashSet<ClipId> = if copy { HashSet::new() } else { found.iter().map(|(_, c)| c.id).collect() };
    check_places(p, &places, &leaving)?;
    take(p, &leaving);
    let mut made = Vec::with_capacity(found.len());
    for ((_, mut clip), (row, start, _)) in found.into_iter().zip(places) {
        clip.start = start;
        if copy {
            clip.id = p.new_clip_id()?;
        }
        made.push(clip.id.0);
        put(p, row, clip)?;
    }
    Ok(json!({ "clips": made }))
}

fn remove(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let p = &mut session.project;
    let ids: Vec<ClipId> = rows_of(p, params)?.into_iter().map(|(_, c)| c.id).collect();
    take(p, &ids.iter().copied().collect());
    Ok(json!({ "removed": ids.iter().map(|id| id.0).collect::<Vec<_>>() }))
}

fn slip(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let offset = Args::new(params).f64("offset")?;
    let p = &mut session.project;
    let (lane, index) = placed(p, params)?;
    let clip = p.arrangement.lanes.get(lane).and_then(|l| l.clips.get(index)).ok_or("the clip is missing")?;
    let length = p.contents.iter().find(|c| c.id == clip.content).map(|c| c.length).ok_or("the pattern is missing")?;
    if !(offset >= 0.0 && offset < length) {
        return Err(format!("offset must be from 0 to less than the pattern's {length} beats, got {offset}").into());
    }
    let clip = p.arrangement.lanes.get_mut(lane).and_then(|l| l.clips.get_mut(index)).ok_or("the clip is missing")?;
    clip.offset = offset;
    Ok(json!({ "clip": clip.id.0, "offset": offset }))
}

/// "Pattern n", with the first free n after the number of patterns there are.
fn next_name(p: &Project) -> String {
    let count = p.contents.iter().filter(|c| c.is_pattern()).count();
    let mut names = (count + 1..).map(|n| format!("Pattern {n}"));
    names.find(|name| p.contents.iter().all(|c| c.name != *name)).unwrap_or_default()
}

/// Where a pattern lands, from `start`.
fn start_beat(args: &Args) -> Result<f64, CommandError> {
    let start = args.f64("start")?;
    if !(0.0..=MAX_START_BEAT).contains(&start) {
        return Err(format!("start must be between 0 and {MAX_START_BEAT}, got {start}").into());
    }
    Ok(start)
}

/// Refuses a place that a clip of the row, other than `skip`, already covers.
fn check_free(clips: &[Clip], skip: Option<ClipId>, start: f64, length: f64) -> Result<(), CommandError> {
    if clips.iter().any(|c| Some(c.id) != skip && c.start < start + length && start < c.start + c.length) {
        return Err("another pattern is there already".into());
    }
    Ok(())
}

/// The index of the content that `pattern` names.
pub(crate) fn pattern_index(p: &Project, params: &Value) -> Result<usize, CommandError> {
    let id = Args::new(params).index("pattern", "from pattern.list")?;
    p.contents
        .iter()
        .position(|c| c.id.0 as usize == id && c.is_pattern())
        .ok_or_else(|| format!("no pattern has id {id}").into())
}

fn list(session: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let p = &session.project;
    let rows: Vec<&ArrangementLane> = p.arrangement.lanes.iter().filter(|l| l.track.is_none()).collect();
    let patterns: Vec<Value> = p
        .contents
        .iter()
        .filter(|c| c.is_pattern())
        .map(|c| {
            let channels: Vec<Value> = c
                .lanes
                .iter()
                .filter_map(|lane| {
                    let LaneData::Notes(notes) = &lane.data else { return None };
                    let steps: Vec<u32> = notes.iter().map(|n| (n.time / STEP).round() as u32).collect();
                    Some(json!({ "track": lane.target?.0, "steps": steps }))
                })
                .collect();
            let places: Vec<Value> = rows
                .iter()
                .enumerate()
                .flat_map(|(row, l)| l.clips.iter().map(move |clip| (row, clip)))
                .filter(|(_, clip)| clip.content == c.id)
                .map(|(row, clip)| json!({ "clip": clip.id.0, "row": row, "start": clip.start }))
                .collect();
            json!({ "pattern": c.id.0, "name": c.name, "beats": c.length, "channels": channels, "places": places })
        })
        .collect();
    Ok(Value::Array(patterns))
}

fn create(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let steps = args.opt_index("steps", "how many steps")?.unwrap_or(16);
    if !(1..=256).contains(&steps) {
        return Err(format!("steps must be 1 to 256, got {steps}").into());
    }
    let tracks = track_list(&session.project, params)?;
    let p = &mut session.project;
    let name = args.opt_name("name")?.unwrap_or_else(|| next_name(p));
    let id = new_content_id(p)?;
    let lanes: Vec<ContentLane> =
        tracks.iter().map(|track| ContentLane { target: Some(*track), data: LaneData::Notes(Notes::new()) }).collect();
    p.contents.push(ClipContent {
        id,
        name: name.clone(),
        length: steps as f64 * STEP,
        lanes: lanes.into(),
        extensions: Default::default(),
        scale: None,
        linked: true,
    });
    Ok(json!({ "pattern": id.0, "name": name }))
}

fn rename(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let index = pattern_index(&session.project, params)?;
    let name = Args::new(params).name("name")?;
    let content = session.project.contents.get_mut(index).ok_or("the pattern is missing")?;
    content.name.clone_from(&name);
    Ok(json!({ "pattern": content.id.0, "name": name }))
}

fn set_length(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let steps = Args::new(params).index("steps", "how many steps")?;
    if !(1..=256).contains(&steps) {
        return Err(format!("steps must be 1 to 256, got {steps}").into());
    }
    let p = &mut session.project;
    let index = pattern_index(p, params)?;
    let content = p.contents.get_mut(index).ok_or("the pattern is missing")?;
    let length = steps as f64 * STEP;
    let old = std::mem::replace(&mut content.length, length);
    let id = content.id;
    let mut changed = Vec::new();
    for lane in p.arrangement.lanes.iter_mut().filter(|l| l.track.is_none()) {
        let starts: Vec<(ClipId, f64)> = lane.clips.iter().map(|c| (c.id, c.start)).collect();
        // The places that play the whole pattern, from its start and once.
        let whole = lane
            .clips
            .iter_mut()
            .filter(|c| c.content == id && c.offset == 0.0 && c.loop_range.is_none() && (c.length - old).abs() < 1e-9);
        for clip in whole {
            let next = starts.iter().filter(|(other, start)| *other != clip.id && *start > clip.start);
            let room = next.map(|(_, start)| start - clip.start).fold(f64::INFINITY, f64::min);
            let new = length.min(room.max(clip.length));
            if new != clip.length {
                clip.length = new;
                clip.fit_fades();
                changed.push(clip.id.0);
            }
        }
    }
    Ok(json!({ "pattern": id.0, "steps": steps, "beats": length, "clips": changed }))
}

fn set_step(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let index = pattern_index(&session.project, params)?;
    let track = track_id(&session.project, params)?;
    let step = args.index("step", "a sixteenth, from 0")?;
    let on = args.bool("on")?;
    let key = args.opt_index("key", "a MIDI key")?.unwrap_or(60);
    let velocity = args.opt_f64("velocity")?.unwrap_or(0.8);
    let content = session.project.contents.get_mut(index).ok_or("the pattern is missing")?;
    let time = step as f64 * STEP;
    if time >= content.length || key > 127 || !(0.0..=1.0).contains(&velocity) {
        return Err("step, key or velocity is out of range".into());
    }
    let lane = content
        .lanes
        .iter_mut()
        .find(|l| l.target == Some(track))
        .ok_or("the track is not a channel of this pattern")?;
    let LaneData::Notes(notes) = &mut lane.data else { return Err("the channel holds audio".into()) };
    let key = key as u8;
    notes.retain(|n| (n.time - time).abs() > STEP / 2.0 || (on && n.key != key));
    if on {
        notes.push(Note::new(time, STEP, key, velocity as f32));
        notes.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
    Ok(json!({ "track": track.0, "step": step, "on": on }))
}

/// The arrangement lane of free row `row`, made with the rows before it when missing.
pub(super) fn free_row(p: &mut Project, row: usize) -> Result<usize, CommandError> {
    if row > 63 {
        return Err("row must be 0 to 63".into());
    }
    loop {
        let free = p.arrangement.lanes.iter().enumerate().filter(|(_, l)| l.track.is_none()).map(|(i, _)| i);
        let free: Vec<usize> = free.collect();
        if let Some(&lane) = free.get(row) {
            return Ok(lane);
        }
        let id = p.new_lane_id()?;
        let name = format!("Row {}", free.len() + 1);
        p.arrangement.lanes.push(ArrangementLane { id, name, track: None, clips: Vec::new() });
    }
}

fn place(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let start = start_beat(&args)?;
    let row = args.opt_index("row", "a free row")?.unwrap_or(0);
    let p = &mut session.project;
    let index = pattern_index(p, params)?;
    let (content, length): (ContentId, f64) =
        p.contents.get(index).map(|c| (c.id, c.length)).ok_or("the pattern is missing")?;
    let lane = free_row(p, row)?;
    let id = p.new_clip_id()?;
    let clips = &mut p.arrangement.lanes.get_mut(lane).ok_or("the row is missing")?.clips;
    check_free(clips, None, start, length)?;
    clips.push(Clip { id, ..Clip::new(content, start, length) });
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(json!({ "clip": id.0, "row": row, "start": start, "length": length }))
}

fn unplace(session: &mut Session, params: &Value) -> Result<Value, CommandError> {
    let args = Args::new(params);
    let start = args.f64("start")?;
    let row = args.opt_index("row", "a free row")?.unwrap_or(0);
    let lanes = &mut session.project.arrangement.lanes;
    let lane = lanes.iter_mut().filter(|l| l.track.is_none()).nth(row).ok_or("the row is missing")?;
    let at = lane.clips.iter().position(|c| c.start <= start && start < c.start + c.length);
    let clip = lane.clips.remove(at.ok_or("nothing is there")?);
    Ok(json!({ "removed": clip.id.0 }))
}
