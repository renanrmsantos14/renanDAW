// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `pattern.*` commands, and `note.*` on a placed pattern: `track` says which of its channels.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test helpers outside #[test] functions

use renandaw_model::*;
use renandaw_session::Session;
use serde_json::json;

use crate::support::run;

#[test]
fn notes_of_a_placed_pattern_are_a_channels() {
    let mut s = Session::new(Project::default());
    let a = run(&mut s, "track.add", json!({ "kind": "midi" })).unwrap();
    let b = run(&mut s, "track.add", json!({ "kind": "midi" })).unwrap();
    let id = |v: &serde_json::Value| v["id"].as_u64().or_else(|| v["track"].as_u64()).expect("a track id");
    let (a, b) = (id(&a), id(&b));
    run(&mut s, "pattern.create", json!({ "tracks": [a, b], "name": "P" })).unwrap();
    let pattern = run(&mut s, "pattern.list", json!({})).unwrap()[0]["pattern"].clone();
    run(&mut s, "pattern.setStep", json!({ "pattern": pattern, "track": b, "step": 2, "on": true })).unwrap();
    run(&mut s, "pattern.place", json!({ "pattern": pattern, "start": 0 })).unwrap();
    let clip = s.project().arrangement.lanes.iter().flat_map(|l| &l.clips).next().unwrap().id.0;

    // Without the channel: refused, naming them, and nothing changes.
    let miss = run(&mut s, "note.list", json!({ "clip": clip })).unwrap_err();
    assert!(miss.contains(&format!("{a}, {b}")), "{miss}");
    let note = json!([{ "time": 1, "length": 0.5, "key": 64 }]);
    assert!(run(&mut s, "note.add", json!({ "clip": clip, "notes": note })).is_err());

    run(&mut s, "note.add", json!({ "clip": clip, "track": b, "notes": note })).unwrap();
    let keys = |s: &mut Session, t: u64| {
        let list = run(s, "note.list", json!({ "clip": clip, "track": t })).unwrap();
        list.as_array().unwrap().iter().map(|n| n["key"].as_u64().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(keys(&mut s, b), [60, 64]);
    assert!(keys(&mut s, a).is_empty());
}

/// A session with one MIDI track and one pattern of 4 beats on it: the track and the pattern.
fn one_pattern() -> (Session, u64, u64) {
    let mut s = Session::new(Project::default());
    let made = run(&mut s, "track.add", json!({ "kind": "midi" })).unwrap();
    let track = made["id"].as_u64().or_else(|| made["track"].as_u64()).expect("a track id");
    let made = run(&mut s, "pattern.create", json!({ "tracks": [track] })).unwrap();
    (s, track, made["pattern"].as_u64().unwrap())
}

/// Every placed pattern as (pattern, row, start), in the order `pattern.list` gives them.
fn places(s: &mut Session) -> Vec<(u64, u64, f64)> {
    let list = run(s, "pattern.list", json!({})).unwrap();
    let of = |p: &serde_json::Value| {
        let pattern = p["pattern"].as_u64().unwrap();
        let places = p["places"].as_array().unwrap().clone();
        places.into_iter().map(move |c| (pattern, c["row"].as_u64().unwrap(), c["start"].as_f64().unwrap()))
    };
    list.as_array().unwrap().iter().flat_map(of).collect()
}

#[test]
fn patterns_never_overlap_on_a_row() {
    let (mut s, _, p) = one_pattern();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 4 })).unwrap();
    for start in [1, 4, 7] {
        let error = run(&mut s, "pattern.place", json!({ "pattern": p, "start": start })).unwrap_err();
        assert!(error.contains("already"), "{error}");
    }
    // Right before, right after and on another row there is room.
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 8 })).unwrap();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 5, "row": 1 })).unwrap();
    assert_eq!(places(&mut s), [(p, 0, 0.0), (p, 0, 4.0), (p, 0, 8.0), (p, 1, 5.0)]);
}

#[test]
fn a_placed_pattern_moves_and_is_taken_off() {
    let (mut s, _, p) = one_pattern();
    let clip = run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap()["clip"].clone();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 8 })).unwrap();
    // Over itself is fine, over the other one is not.
    run(&mut s, "pattern.move", json!({ "clip": clip, "start": 2 })).unwrap();
    assert!(run(&mut s, "pattern.move", json!({ "clip": clip, "start": 6 })).is_err());
    assert_eq!(places(&mut s), [(p, 0, 2.0), (p, 0, 8.0)]);
    run(&mut s, "pattern.move", json!({ "clip": clip, "start": 6, "row": 1 })).unwrap();
    assert_eq!(places(&mut s), [(p, 0, 8.0), (p, 1, 6.0)]);

    // Any beat it covers takes it off; its end does not.
    assert!(run(&mut s, "pattern.unplace", json!({ "start": 10, "row": 1 })).is_err());
    run(&mut s, "pattern.unplace", json!({ "start": 9, "row": 1 })).unwrap();
    assert_eq!(places(&mut s), [(p, 0, 8.0)]);
}

#[test]
fn a_unique_copy_is_edited_alone_under_a_free_name() {
    let (mut s, track, p) = one_pattern();
    // Takes the name the copy would get.
    run(&mut s, "pattern.create", json!({ "tracks": [track], "name": "Pattern 3" })).unwrap();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap();
    let clip = run(&mut s, "pattern.place", json!({ "pattern": p, "start": 4 })).unwrap()["clip"].clone();
    let copy = run(&mut s, "pattern.makeUnique", json!({ "clip": clip })).unwrap();
    assert_eq!(copy["name"], "Pattern 4");
    let copy = copy["pattern"].as_u64().unwrap();
    assert_eq!(places(&mut s), [(p, 0, 0.0), (copy, 0, 4.0)]);

    run(&mut s, "pattern.setStep", json!({ "pattern": copy, "track": track, "step": 1, "on": true })).unwrap();
    let list = run(&mut s, "pattern.list", json!({})).unwrap();
    let steps = |id: u64| {
        let all = list.as_array().unwrap();
        all.iter().find(|x| x["pattern"] == id).unwrap()["channels"][0]["steps"].clone()
    };
    assert_eq!((steps(p), steps(copy)), (json!([]), json!([1])));
}

#[test]
fn a_step_holds_a_chord_until_it_is_cleared() {
    let (mut s, track, p) = one_pattern();
    let set = |s: &mut Session, on: bool, key: u8| {
        run(s, "pattern.setStep", json!({ "pattern": p, "track": track, "step": 0, "on": on, "key": key })).unwrap();
    };
    let steps = |s: &mut Session| run(s, "pattern.list", json!({})).unwrap()[0]["channels"][0]["steps"].clone();
    set(&mut s, true, 60);
    set(&mut s, true, 64);
    // The same key again replaces its note.
    set(&mut s, true, 64);
    assert_eq!(steps(&mut s), json!([0, 0]));
    set(&mut s, false, 60);
    assert_eq!(steps(&mut s), json!([]));
}

/// The keys, times, lengths and velocities of a pattern's notes, read without a clip.
fn read(s: &mut Session, pattern: u64, track: u64) -> Vec<(u64, f64, f64, u64)> {
    let list = run(s, "note.list", json!({ "pattern": pattern, "track": track })).unwrap();
    let of = |n: &serde_json::Value| {
        let number = |key: &str| n[key].as_f64().unwrap();
        (n["key"].as_u64().unwrap(), number("time"), number("length"), number("velocity").round() as u64)
    };
    list.as_array().unwrap().iter().map(of).collect()
}

#[test]
fn a_pattern_on_no_row_is_edited_by_itself() {
    let (mut s, track, p) = one_pattern();
    let at = |mut more: serde_json::Value| {
        more["pattern"] = p.into();
        more["track"] = track.into();
        more
    };
    run(&mut s, "note.add", at(json!({ "notes": [{ "time": 0, "length": 1, "key": 60, "velocity": 100 }] }))).unwrap();
    assert_eq!(read(&mut s, p, track), [(60, 0.0, 1.0, 100)]);
    run(&mut s, "note.move", at(json!({ "notes": [0], "beats": 1, "semitones": 2 }))).unwrap();
    run(&mut s, "note.resize", at(json!({ "notes": [0], "length": 0.5 }))).unwrap();
    run(&mut s, "note.setVelocity", at(json!({ "notes": [0], "velocity": 90 }))).unwrap();
    assert_eq!(read(&mut s, p, track), [(62, 1.0, 0.5, 90)]);
    run(&mut s, "note.delete", at(json!({ "notes": [0] }))).unwrap();
    assert!(read(&mut s, p, track).is_empty());
    // One command, one undo step.
    run(&mut s, "edit.undo", json!({})).unwrap();
    assert_eq!(read(&mut s, p, track), [(62, 1.0, 0.5, 90)]);
}

#[test]
fn a_note_command_takes_a_pattern_or_a_clip() {
    let (mut s, track, p) = one_pattern();
    let clip = run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap()["clip"].clone();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 4 })).unwrap();
    let before = s.project().clone();
    for (params, says) in [
        (json!({ "pattern": p, "clip": clip, "track": track }), "give pattern or clip, not both"),
        (json!({ "pattern": p, "index": 0, "track": track }), "give pattern or index, not both"),
        (json!({ "pattern": p }), "give track too"),
        (json!({ "pattern": 999, "track": track }), "no pattern has id 999"),
    ] {
        let error = run(&mut s, "note.list", params).unwrap_err();
        assert!(error.contains(says), "{error}");
    }
    // Neither form: the error such a call always had.
    let error = run(&mut s, "note.list", json!({ "track": track })).unwrap_err();
    assert!(error.contains("give index (an arrangement clip) or scene (a launcher clip)"), "{error}");
    assert_eq!(s.project(), &before);

    // Edited by itself, a placed pattern changes in every place of it, and is not copied.
    let note = json!([{ "time": 1, "length": 1, "key": 67 }]);
    run(&mut s, "note.add", json!({ "pattern": p, "track": track, "notes": note })).unwrap();
    assert_eq!(s.project().contents.len(), before.contents.len());
    let list = run(&mut s, "note.list", json!({ "clip": clip, "track": track })).unwrap();
    assert_eq!(list[0]["key"], 67);
    assert_eq!(places(&mut s), [(p, 0, 0.0), (p, 0, 4.0)]);
}

#[test]
fn a_pattern_is_renamed_placed_or_not() {
    let (mut s, _, p) = one_pattern();
    let name = |s: &mut Session| run(s, "pattern.list", json!({})).unwrap()[0]["name"].clone();
    run(&mut s, "pattern.rename", json!({ "pattern": p, "name": "Drums" })).unwrap();
    assert_eq!(name(&mut s), "Drums");
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap();
    run(&mut s, "pattern.rename", json!({ "pattern": p, "name": "Bass" })).unwrap();
    assert_eq!(name(&mut s), "Bass");
    run(&mut s, "edit.undo", json!({})).unwrap();
    assert_eq!(name(&mut s), "Drums");
    assert!(run(&mut s, "pattern.rename", json!({ "pattern": p, "name": " " })).is_err());
    let error = run(&mut s, "pattern.rename", json!({ "pattern": 999, "name": "x" })).unwrap_err();
    assert!(error.contains("no pattern has id 999"), "{error}");
}

#[test]
fn a_patterns_length_is_set_and_its_notes_are_kept() {
    let (mut s, track, p) = one_pattern();
    run(&mut s, "pattern.setStep", json!({ "pattern": p, "track": track, "step": 12, "on": true })).unwrap();
    let steps = |s: &mut Session| run(s, "pattern.list", json!({})).unwrap()[0]["beats"].clone();
    for bad in [0, 257, -1] {
        assert!(run(&mut s, "pattern.setLength", json!({ "pattern": p, "steps": bad })).is_err(), "{bad}");
    }
    for (count, beats) in [(1, 0.25), (256, 64.0), (8, 2.0)] {
        run(&mut s, "pattern.setLength", json!({ "pattern": p, "steps": count })).unwrap();
        assert_eq!(steps(&mut s), json!(beats));
    }
    // The note past the end is kept.
    assert_eq!(read(&mut s, p, track).len(), 1);
    run(&mut s, "edit.undo", json!({})).unwrap();
    assert_eq!(steps(&mut s), json!(64.0));
}

#[test]
fn a_drag_of_the_length_leaves_a_trimmed_place_as_it_was() {
    let (mut s, _, p) = one_pattern();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap();
    let row = s.project().arrangement.lanes.iter().find(|l| l.track.is_none()).unwrap();
    let place = row.clips[0].id.0;
    run(&mut s, "clip.setLength", json!({ "clip": place, "length": 2 })).unwrap();
    // Down past the place's own length and back up.
    for steps in [12, 8, 12, 16] {
        run(&mut s, "pattern.setLength", json!({ "pattern": p, "steps": steps, "gesture": "drag" })).unwrap();
    }
    assert_eq!(spans(&s), [(0.0, 2.0)]);
}

/// The (start, length) of every clip on the first pattern row.
fn spans(s: &Session) -> Vec<(f64, f64)> {
    let row = s.project().arrangement.lanes.iter().find(|l| l.track.is_none()).unwrap();
    let mut spans: Vec<_> = row.clips.iter().map(|c| (c.start, c.length)).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    spans
}

#[test]
fn places_follow_a_patterns_length_without_overlapping() {
    let (mut s, _, p) = one_pattern();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 0 })).unwrap();
    run(&mut s, "pattern.place", json!({ "pattern": p, "start": 6 })).unwrap();
    run(&mut s, "pattern.setLength", json!({ "pattern": p, "steps": 8 })).unwrap();
    assert_eq!(spans(&s), [(0.0, 2.0), (6.0, 2.0)]);
    // The first grows only up to the next one.
    run(&mut s, "pattern.setLength", json!({ "pattern": p, "steps": 32 })).unwrap();
    assert_eq!(spans(&s), [(0.0, 6.0), (6.0, 8.0)]);
    // Capped, it no longer plays the whole pattern, so it keeps its length.
    run(&mut s, "pattern.setLength", json!({ "pattern": p, "steps": 16 })).unwrap();
    assert_eq!(spans(&s), [(0.0, 6.0), (6.0, 4.0)]);
    run(&mut s, "edit.undo", json!({})).unwrap();
    assert_eq!(spans(&s), [(0.0, 6.0), (6.0, 8.0)]);
}
