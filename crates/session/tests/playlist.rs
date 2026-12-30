// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pattern.setEnabled` and `lane.rename`, the Playlist's mute and row names.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

use renandaw_engine::{AudioPool, Renderer};
use renandaw_model::*;
use renandaw_session::{Player, Session};
use serde_json::{Value, json};

use crate::support::run;

/// A session with one MIDI track heard as a tone and a pattern with a note on its first step,
/// placed on row 0 at beat 0 and on row 1 at beat 4: the session and the two places' clip ids.
fn two_places() -> (Session, u64, u64) {
    let mut s = crate::support::toned(Project::default());
    let made = run(&mut s, "track.add", json!({ "kind": "midi" })).unwrap();
    let track = made["id"].as_u64().or_else(|| made["track"].as_u64()).unwrap();
    let made = run(&mut s, "pattern.create", json!({ "tracks": [track] })).unwrap();
    let pattern = made["pattern"].as_u64().unwrap();
    run(&mut s, "pattern.setStep", json!({ "pattern": pattern, "track": track, "step": 0, "on": true })).unwrap();
    let place = |s: &mut Session, start: u64, row: u64| {
        let params = json!({ "pattern": pattern, "start": start, "row": row });
        run(s, "pattern.place", params).unwrap()["clip"].as_u64().unwrap()
    };
    let (a, b) = (place(&mut s, 0, 0), place(&mut s, 4, 1));
    (s, a, b)
}

/// Whether each place, by its clip id, plays.
fn enabled(s: &Session, id: u64) -> bool {
    let lanes = &s.project().arrangement.lanes;
    lanes.iter().flat_map(|l| &l.clips).find(|c| u64::from(c.id.0) == id).unwrap().enabled
}

/// The loudest sample of the first and of the second bar, played by a renderer run by hand.
fn peaks(s: &mut Session) -> (f32, f32) {
    let project = s.project().clone();
    let mut renderer = Renderer::stopped(&project, &AudioPool::new(), 48_000, renandaw_session::devices()).unwrap();
    renderer.set_offline(true);
    s.attach_player(Player::new(renderer.controller(), None));
    run(s, "transport.play", json!({})).unwrap();
    // 120 bpm: a bar of 4 beats is 96 000 frames.
    let mut bar = || {
        let mut out = vec![0.0f32; 2 * 96_000];
        for chunk in out.chunks_mut(2 * 256) {
            renderer.process(chunk);
        }
        out.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    };
    let peaks = (bar(), bar());
    run(s, "transport.stop", json!({})).unwrap();
    peaks
}

#[test]
fn a_muted_place_stays_and_is_silent() {
    let (mut s, a, b) = two_places();
    let (first, second) = peaks(&mut s);
    assert!(first > 0.01 && second > 0.01, "{first} {second}");

    let done = run(&mut s, "pattern.setEnabled", json!({ "clips": [{ "clip": b }, { "clip": b }], "enabled": false }));
    assert_eq!(done.unwrap(), json!({ "enabled": false, "clips": [b] }));
    assert!(enabled(&s, a) && !enabled(&s, b));
    let (first, second) = peaks(&mut s);
    assert!(first > 0.01, "the other place plays: {first}");
    assert_eq!(second, 0.0);

    run(&mut s, "pattern.setEnabled", json!({ "clips": [{ "clip": b }], "enabled": true })).unwrap();
    assert!(peaks(&mut s).1 > 0.01);
}

#[test]
fn several_places_are_muted_in_one_undo_step_and_survive_saving() {
    let (mut s, a, b) = two_places();
    let both = json!({ "clips": [{ "clip": a }, { "clip": b }], "enabled": false });
    run(&mut s, "pattern.setEnabled", both).unwrap();
    assert_eq!(peaks(&mut s), (0.0, 0.0));
    let saved = renandaw_project_file::to_json(s.project());
    let loaded = Session::new(renandaw_project_file::from_json(&saved).unwrap());
    assert!(!enabled(&loaded, a) && !enabled(&loaded, b));

    run(&mut s, "edit.undo", json!({})).unwrap();
    assert!(enabled(&s, a) && enabled(&s, b));
    run(&mut s, "edit.redo", json!({})).unwrap();
    assert!(!enabled(&s, a) && !enabled(&s, b));
}

#[test]
fn a_pattern_on_a_tracks_lane_is_muted_too() {
    let (mut s, a, _) = two_places();
    let mut project = s.project().clone();
    let mut clip = project.arrangement.lanes.iter().flat_map(|l| &l.clips).find(|c| u64::from(c.id.0) == a).cloned();
    let lane = project.arrangement.lanes.iter_mut().find(|l| l.track.is_some()).unwrap();
    if let Some(other) = clip.take() {
        lane.clips.push(Clip { id: ClipId(9000), ..other });
    }
    s = Session::new(project);
    run(&mut s, "pattern.setEnabled", json!({ "clips": [{ "clip": 9000 }], "enabled": false })).unwrap();
    assert!(!enabled(&s, 9000) && enabled(&s, a));
}

#[test]
fn bad_mute_requests_change_nothing() {
    let (mut s, a, _) = two_places();
    let before = s.project().clone();
    let bad = [
        json!({}),
        json!({ "clips": [{ "clip": a }] }),
        json!({ "enabled": false }),
        json!({ "clips": [], "enabled": false }),
        json!({ "clips": a, "enabled": false }),
        json!({ "clips": [a], "enabled": false }),
        json!({ "clips": [{}], "enabled": false }),
        json!({ "clips": [{ "track": 1, "index": 0 }], "enabled": false }),
        json!({ "clips": [{ "clip": a }, { "clip": 999 }], "enabled": false }),
        json!({ "clips": [{ "clip": -1 }], "enabled": false }),
        json!({ "clips": [{ "clip": 5_000_000_000u64 }], "enabled": false }),
        json!({ "clips": [{ "clip": a }], "enabled": "no" }),
    ];
    for params in bad {
        assert!(run(&mut s, "pattern.setEnabled", params.clone()).is_err(), "{params}");
    }
    assert_eq!(*s.project(), before);
}

fn rows(s: &Session) -> Vec<String> {
    s.project().arrangement.lanes.iter().filter(|l| l.track.is_none()).map(|l| l.name.clone()).collect()
}

#[test]
fn a_row_is_renamed_undone_and_saved() {
    let (mut s, _, _) = two_places();
    let done: Value = run(&mut s, "lane.rename", json!({ "row": 1, "name": "  Drums " })).unwrap();
    assert_eq!((&done["row"], &done["name"]), (&json!(1), &json!("Drums")));
    assert_eq!(rows(&s), ["Row 1", "Drums"]);
    let saved = renandaw_project_file::to_json(s.project());
    let loaded = Session::new(renandaw_project_file::from_json(&saved).unwrap());
    assert_eq!(rows(&loaded), ["Row 1", "Drums"]);
    run(&mut s, "edit.undo", json!({})).unwrap();
    assert_eq!(rows(&s), ["Row 1", "Row 2"]);
    run(&mut s, "edit.redo", json!({})).unwrap();
    assert_eq!(rows(&s), ["Row 1", "Drums"]);

    // A row not used yet is made, with the rows before it.
    run(&mut s, "lane.rename", json!({ "row": 3, "name": "Bass" })).unwrap();
    assert_eq!(rows(&s), ["Row 1", "Drums", "Row 3", "Bass"]);
}

#[test]
fn bad_row_names_change_nothing() {
    let (mut s, _, _) = two_places();
    let before = s.project().clone();
    let bad = [
        json!({}),
        json!({ "row": 0 }),
        json!({ "name": "x" }),
        json!({ "row": 0, "name": "  " }),
        json!({ "row": 0, "name": 3 }),
        json!({ "row": -1, "name": "x" }),
        json!({ "row": 1.5, "name": "x" }),
        json!({ "row": 64, "name": "x" }),
        json!({ "row": u64::MAX, "name": "x" }),
    ];
    for params in bad {
        assert!(run(&mut s, "lane.rename", params.clone()).is_err(), "{params}");
    }
    assert_eq!(*s.project(), before);
}
