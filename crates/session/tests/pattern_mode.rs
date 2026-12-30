// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `transport.setPatternMode` (`docs/spec/ui-pattern-workspace.md` › Pattern mode), driving a real
//! renderer through its controller, rendered offline here instead of on an audio device.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

use renandaw_engine::{AudioPool, Renderer};
use renandaw_model::Project;
use renandaw_session::{CommandKind, Player, Projects, Session, commands};
use serde_json::{Value, json};

use crate::support::run;

const SR: u32 = 48_000;
/// Frames per beat at 120 bpm.
const BEAT: usize = SR as usize / 2;

/// Two MIDI tracks and a pattern of 4 beats on both, on no row, with a step on beat 0 of the
/// first: the session with its renderer, the first track and the pattern.
fn playing() -> (Session, Renderer, u64, u64) {
    let mut session = crate::support::toned(Project::default());
    let mut track = || {
        let made = run(&mut session, "track.add", json!({ "kind": "midi" })).unwrap();
        made["id"].as_u64().or_else(|| made["track"].as_u64()).unwrap()
    };
    let (a, b) = (track(), track());
    let made = run(&mut session, "pattern.create", json!({ "tracks": [a, b], "name": "Groove" })).unwrap();
    let pattern = made["pattern"].as_u64().unwrap();
    run(&mut session, "pattern.setStep", json!({ "pattern": pattern, "track": a, "step": 0, "on": true })).unwrap();
    let renderer = attach(&mut session);
    (session, renderer, a, pattern)
}

fn attach(session: &mut Session) -> Renderer {
    let mut renderer =
        Renderer::stopped(session.project(), &AudioPool::new(), SR, renandaw_session::devices()).unwrap();
    renderer.set_offline(true);
    session.attach_player(Player::new(renderer.controller(), None));
    renderer
}

/// The loudest sample of the next `frames` frames.
fn peak(renderer: &mut Renderer, frames: usize) -> f32 {
    let mut out = vec![0.0f32; 2 * frames];
    for chunk in out.chunks_mut(2 * 256) {
        renderer.process(chunk);
    }
    out.iter().fold(0.0, |m, s| m.max(s.abs()))
}

fn state(session: &mut Session) -> Value {
    run(session, "launcher.state", json!({})).unwrap()
}

#[test]
fn a_pattern_on_no_row_plays_in_a_loop_until_the_mode_is_turned_off() {
    let (mut session, mut renderer, _, pattern) = playing();
    // The Song is empty: silence.
    run(&mut session, "transport.play", json!({})).unwrap();
    assert_eq!(peak(&mut renderer, BEAT), 0.0);
    run(&mut session, "transport.stop", json!({})).unwrap();
    assert_eq!((&state(&mut session)["pattern_mode"], &state(&mut session)["pattern"]), (&json!(false), &Value::Null));

    let on = run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    assert_eq!(on, json!({ "pattern_mode": true, "pattern": pattern, "name": "Groove", "length": 4.0 }));
    assert_eq!(session.playing_pattern().map(|id| u64::from(id.0)), Some(pattern));
    // Turning it on starts nothing.
    assert_eq!(peak(&mut renderer, BEAT), 0.0);
    run(&mut session, "transport.play", json!({})).unwrap();
    assert!(peak(&mut renderer, BEAT) > 0.01, "the first pass");
    peak(&mut renderer, 3 * BEAT);
    assert!(peak(&mut renderer, BEAT) > 0.01, "the second pass");
    let now = state(&mut session);
    assert_eq!((&now["pattern_mode"], &now["pattern"], &now["running"]), (&json!(true), &json!(pattern), &json!(true)));
    let beat = now["beat"].as_f64().unwrap();
    assert!((0.9..1.1).contains(&beat), "5 beats in, 1 beat into the pattern: {beat}");

    let off = run(&mut session, "transport.setPatternMode", json!({ "on": false })).unwrap();
    assert_eq!(off, json!({ "pattern_mode": false, "pattern": null }));
    assert_eq!(session.playing_pattern(), None);
    peak(&mut renderer, BEAT);
    assert_eq!(peak(&mut renderer, 4 * BEAT), 0.0, "the empty Song again");
}

#[test]
fn a_missing_or_unknown_pattern_is_refused_and_the_song_stays() {
    let (mut session, _renderer, _, pattern) = playing();
    for params in [json!({ "on": true }), json!({ "on": true, "pattern": 999 }), json!({ "pattern": pattern })] {
        run(&mut session, "transport.setPatternMode", params).unwrap_err();
        assert_eq!(session.playing_pattern(), None);
    }
    // A refused change leaves the pattern that plays.
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": 999 })).unwrap_err();
    assert_eq!(session.playing_pattern().map(|id| u64::from(id.0)), Some(pattern));
}

#[test]
fn the_mode_is_no_change_to_the_project() {
    let (mut session, _renderer, _, pattern) = playing();
    let spec = commands().iter().find(|c| c.id == "transport.setPatternMode").unwrap();
    assert_eq!(spec.kind, CommandKind::TRANSPORT);
    let dir = crate::temp_dir::TempDir::new("pattern-mode");
    session.save(&dir.join("song.renandaw"), false).unwrap();
    assert!(!session.has_unsaved_changes());
    let before = session.project().clone();
    let history = run(&mut session, "edit.history", json!({}));
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    assert_eq!(run(&mut session, "edit.history", json!({})), history, "no undo step");
    run(&mut session, "transport.setPatternMode", json!({ "on": false })).unwrap();
    assert_eq!(session.project(), &before);
    assert!(!session.has_unsaved_changes());
    // Undo still takes back the edit made before the mode: the step.
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    run(&mut session, "edit.undo", json!({})).unwrap();
    assert!(session.project() != &before);
    assert!(session.playing_pattern().is_some());
}

#[test]
fn an_edit_of_the_pattern_is_heard() {
    let (mut session, mut renderer, track, pattern) = playing();
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    run(&mut session, "transport.play", json!({})).unwrap();
    peak(&mut renderer, 2 * BEAT);
    assert_eq!(peak(&mut renderer, BEAT), 0.0, "nothing on beat 2 yet");
    let step = |on: bool| json!({ "pattern": pattern, "track": track, "step": 8, "on": on });
    run(&mut session, "pattern.setStep", step(true)).unwrap();
    peak(&mut renderer, 3 * BEAT);
    assert!(peak(&mut renderer, BEAT) > 0.01, "step 8 is beat 2, on the next pass");
    run(&mut session, "pattern.setStep", step(false)).unwrap();
    peak(&mut renderer, 3 * BEAT);
    assert_eq!(peak(&mut renderer, BEAT), 0.0);
}

#[test]
fn a_pattern_taken_away_goes_back_to_the_song() {
    let (mut session, mut renderer, _, pattern) = playing();
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    run(&mut session, "transport.play", json!({})).unwrap();
    peak(&mut renderer, BEAT);
    // The step, then the pattern itself.
    run(&mut session, "edit.undo", json!({})).unwrap();
    run(&mut session, "edit.undo", json!({})).unwrap();
    assert!(session.project().contents.is_empty());
    assert_eq!(session.playing_pattern(), None);
    peak(&mut renderer, BEAT);
    let now = state(&mut session);
    assert_eq!((&now["pattern_mode"], &now["pattern"]), (&json!(false), &Value::Null));
    // Back again, the pattern does not start playing by itself.
    run(&mut session, "edit.redo", json!({})).unwrap();
    assert_eq!(session.playing_pattern(), None);
}

#[test]
fn a_new_output_goes_on_with_the_pattern() {
    let (mut session, _old, _, pattern) = playing();
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    let mut renderer = attach(&mut session);
    run(&mut session, "transport.play", json!({})).unwrap();
    assert!(peak(&mut renderer, BEAT) > 0.01);
}

#[test]
fn an_export_is_the_song_whatever_the_transport_plays() {
    let (mut session, _renderer, track, pattern) = playing();
    // The Song: another pattern, one beat in.
    let made = run(&mut session, "pattern.create", json!({ "tracks": [track] })).unwrap();
    let other = made["pattern"].clone();
    run(&mut session, "pattern.setStep", json!({ "pattern": other, "track": track, "step": 3, "on": true })).unwrap();
    run(&mut session, "pattern.place", json!({ "pattern": other, "start": 1 })).unwrap();
    let dir = crate::temp_dir::TempDir::new("pattern-mode-export");
    let export = |session: &mut Session, name: &str| {
        let path = dir.join(name);
        run(session, "project.export", json!({ "path": path.display().to_string() })).unwrap();
        std::fs::read(path).unwrap()
    };
    let song = export(&mut session, "song.wav");
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    assert!(export(&mut session, "mode.wav") == song);
}

#[test]
fn the_playlist_is_not_recorded_while_a_pattern_plays() {
    let (mut session, _renderer, track, pattern) = playing();
    run(&mut session, "track.setArm", json!({ "track": track, "armed": true })).unwrap();
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    let error = run(&mut session, "transport.record", json!({ "on": true })).unwrap_err();
    assert!(error.contains("Pattern mode"), "{error}");
    assert!(!session.records_arrangement());
}

#[test]
fn another_open_project_in_front_ends_the_mode() {
    let (mut session, _renderer, _, pattern) = playing();
    run(&mut session, "transport.setPatternMode", json!({ "on": true, "pattern": pattern })).unwrap();
    let mut projects = Projects::new();
    let first = projects.add(session, None).unwrap();
    assert!(projects.get(first).unwrap().playing_pattern().is_some());
    projects.add(Session::new(Project::default()), None).unwrap();
    projects.execute("project.switch", &json!({ "project": first.0 })).unwrap();
    // A new engine for it plays the Song, which is empty.
    let session = projects.get_mut(first).unwrap();
    assert_eq!(session.playing_pattern(), None);
    let mut renderer = attach(session);
    run(session, "transport.play", json!({})).unwrap();
    assert_eq!(peak(&mut renderer, BEAT), 0.0);
}
