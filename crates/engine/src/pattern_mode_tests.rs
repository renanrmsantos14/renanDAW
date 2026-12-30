// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pattern mode (`docs/spec/ui-pattern-workspace.md` › Pattern mode): what the player renders with
//! a pattern set, compared with the same pattern placed alone on the Playlist and looped there.

use std::sync::Arc;

use renandaw_model::*;

use crate::fade_tests::{left, max_diff, project, region};
use crate::{AudioData, AudioPool, Controller, LaunchCommand, Renderer};

const SR: u32 = 8_000;
/// Frames per beat at 120 bpm.
const BEAT: usize = SR as usize / 2;
const SONG: ContentId = ContentId(1);
const PATTERN: ContentId = ContentId(2);
const OTHER: ContentId = ContentId(3);

fn pool() -> AudioPool {
    let mut pool = AudioPool::new();
    let mut add = |name: &str, samples: Vec<f32>| {
        pool.files.insert(name.into(), Arc::new(AudioData { sample_rate: SR, channels: 1, samples }));
    };
    add("song.wav", vec![0.1; 16_000]);
    // A ramp, so every frame says where in the pattern it is.
    add("ramp.wav", (0..16_000).map(|i| i as f32 / 32_000.0).collect());
    add("other.wav", vec![0.3; 16_000]);
    pool
}

fn audio(file: &str) -> LaneData {
    LaneData::Audio(region(file, false, StretchMode::Repitch, 2.0).0)
}

fn pattern(id: ContentId, length: f64, lanes: &[(u32, &str)]) -> ClipContent {
    let lanes: Vec<_> =
        lanes.iter().map(|(track, file)| ContentLane { target: Some(TrackId(*track)), data: audio(file) }).collect();
    ClipContent {
        linked: true,
        id,
        name: format!("Pattern {}", id.0),
        length,
        lanes: lanes.into(),
        extensions: Extensions::default(),
        scale: None,
    }
}

/// A song of 4 beats on track 1, and two patterns on no row: `PATTERN` of 1.5 beats on both
/// tracks (the second at half volume) and `OTHER`.
fn song() -> Project {
    let mut p = project(region("song.wav", false, StretchMode::Repitch, 2.0), 4.0, 0.0, 0.0);
    p.tracks.push(Track {
        content: ContentKinds { notes: false, audio: true },
        channel: Some(ChannelId(2)),
        ..Track::new(TrackId(2), "Second")
    });
    p.channels.push(Channel { volume: 0.5, ..Channel::new(ChannelId(2), "Second") });
    p.launcher = Launcher::default();
    p.contents.push(pattern(PATTERN, 1.5, &[(1, "ramp.wav"), (2, "ramp.wav")]));
    p.contents.push(pattern(OTHER, 4.0, &[(1, "other.wav")]));
    p
}

/// `song` with `content` on a row of its own at `start`.
fn placed(mut p: Project, content: ContentId, start: f64) -> Project {
    let length = p.content(content).unwrap().length;
    p.arrangement
        .lanes
        .push(ArrangementLane { clips: vec![Clip::new(content, start, length)], ..ArrangementLane::default() });
    p
}

/// The pattern alone on the Playlist, looped by the loop region: the ordinary way to hear it.
fn alone(mut p: Project, content: ContentId) -> Project {
    p.arrangement.lanes.clear();
    let length = p.content(content).unwrap().length;
    p.transport.loop_range = Some(LoopRange { start: 0.0, end: length });
    p.transport.loop_enabled = true;
    placed(p, content, 0.0)
}

fn stopped(p: &Project) -> (Renderer, Controller) {
    let mut renderer = Renderer::stopped(p, &pool(), SR, renandaw_device_registry::factory()).unwrap();
    renderer.set_offline(true);
    let controller = renderer.controller();
    (renderer, controller)
}

fn set(controller: &mut Controller, p: &Project, content: Option<ContentId>) {
    controller.set_pattern(content);
    controller.update(p).unwrap();
}

fn run(renderer: &mut Renderer, frames: usize, block: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(block * 2) {
        renderer.process(chunk);
    }
    left(&out)
}

/// `p` played from the start, with `content` set before.
fn heard(p: &Project, content: Option<ContentId>, frames: usize, block: usize) -> Vec<f32> {
    let (mut renderer, mut controller) = stopped(p);
    if content.is_some() {
        set(&mut controller, p, content);
    }
    renderer.handle(LaunchCommand::Play);
    run(&mut renderer, frames, block)
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}

#[test]
fn a_pattern_on_no_row_plays_alone_and_loops_at_its_length() {
    let song = song();
    let frames = 5 * BEAT;
    let mode = heard(&song, Some(PATTERN), frames, 256);
    assert!(peak(&mode) > 0.1, "the pattern sounds");
    assert_eq!(max_diff(&mode, &heard(&alone(song.clone(), PATTERN), None, frames, 256)), 0.0);
    // The middle of the first pass and of the second, 1.5 beats later.
    let length = BEAT * 3 / 2;
    assert_eq!(max_diff(&mode[length / 4..length / 2], &mode[length + length / 4..length + length / 2]), 0.0);
    // Without its second track it is another sound: every track of the pattern plays.
    let mut muted = song;
    muted.channels[1].mute = true;
    let one = heard(&muted, Some(PATTERN), frames, 256);
    assert!(peak(&one) > 0.1 && max_diff(&mode, &one) > 0.05);
}

#[test]
fn a_placed_pattern_plays_from_its_start_whatever_the_playlist_holds() {
    let song = song();
    let busy = placed(placed(song.clone(), PATTERN, 2.5), OTHER, 0.0);
    let frames = 4 * BEAT;
    assert_eq!(
        max_diff(&heard(&busy, Some(PATTERN), frames, 256), &heard(&song, Some(PATTERN), frames, 256)),
        0.0,
        "the Playlist and the other pattern are silent"
    );
}

#[test]
fn the_block_size_changes_nothing() {
    let song = song();
    let frames = 4 * BEAT;
    let whole = heard(&song, Some(PATTERN), frames, 512);
    assert_eq!(max_diff(&whole, &heard(&song, Some(PATTERN), frames, 97)), 0.0);
}

#[test]
fn what_belongs_to_a_place_in_the_song_does_not_reach_the_pattern() {
    let plain = song();
    let mut automated = plain.clone();
    automated.transport.tempo_changes = vec![TempoPoint { beat: 0.5, bpm: 60.0, ramp: false }].into();
    automated.channels[0].automation = vec![AutomationLane {
        param: "volume".into(),
        points: vec![AutomationPoint { beat: 0.0, value: 0.0, curve: Default::default() }].into(),
        enabled: true,
    }];
    let frames = 3 * BEAT;
    assert_eq!(
        max_diff(&heard(&automated, Some(PATTERN), frames, 256), &heard(&plain, Some(PATTERN), frames, 256)),
        0.0
    );
}

#[test]
fn turning_the_mode_off_gives_back_the_song_and_its_play_start_marker() {
    let song = song();
    let (mut renderer, mut controller) = stopped(&song);
    let monitor = renderer.monitor();
    renderer.handle(LaunchCommand::SetPosition { beat: 2.0 });
    set(&mut controller, &song, Some(PATTERN));
    run(&mut renderer, 256, 256);
    assert_eq!((monitor.beat(), monitor.start_beat(), renderer.running()), (0.0, 0.0, false));
    renderer.handle(LaunchCommand::Play);
    run(&mut renderer, 2 * BEAT, 256);
    renderer.handle(LaunchCommand::Stop);
    run(&mut renderer, 256, 256);
    set(&mut controller, &song, None);
    run(&mut renderer, 256, 256);
    assert_eq!((monitor.beat(), monitor.start_beat(), renderer.running()), (2.0, 2.0, false));

    // From there it is the song as a player that never left it plays it.
    let (mut fresh, _) = stopped(&song);
    fresh.handle(LaunchCommand::SetPosition { beat: 2.0 });
    fresh.handle(LaunchCommand::Play);
    renderer.handle(LaunchCommand::Play);
    let song_again = run(&mut renderer, BEAT, 256);
    assert!(peak(&song_again) > 0.05);
    assert_eq!(max_diff(&song_again, &run(&mut fresh, BEAT, 256)), 0.0);
}

#[test]
fn the_position_stays_inside_the_pattern() {
    let song = song();
    let (mut renderer, mut controller) = stopped(&song);
    let monitor = renderer.monitor();
    set(&mut controller, &song, Some(PATTERN));
    run(&mut renderer, 256, 256);
    // 3.25 beats in: two passes of 1.5 and a quarter beat.
    renderer.handle(LaunchCommand::SetPosition { beat: 3.25 });
    run(&mut renderer, 256, 256);
    assert_eq!(monitor.beat(), 0.25);
    renderer.handle(LaunchCommand::Play);
    for _ in 0..40 {
        run(&mut renderer, 400, 400);
        assert!((0.0..1.5).contains(&monitor.beat()), "{}", monitor.beat());
    }
}

#[test]
fn an_edit_is_heard_while_the_pattern_plays() {
    let mut song = song();
    let (mut renderer, mut controller) = stopped(&song);
    set(&mut controller, &song, Some(PATTERN));
    renderer.handle(LaunchCommand::Play);
    run(&mut renderer, 3 * BEAT, 256);
    let length = song.content(PATTERN).unwrap().length;
    let edited = pattern(PATTERN, length, &[(1, "other.wav")]);
    *song.contents.iter_mut().find(|c| c.id == PATTERN).unwrap() = edited;
    controller.update(&song).unwrap();
    // The rest of this pass, then a whole one.
    run(&mut renderer, 3 * BEAT / 2, 256);
    let after = run(&mut renderer, 3 * BEAT / 2, 256);
    // The new sound is a constant, heard at the level the same pattern has alone.
    let reference = heard(&song, Some(PATTERN), BEAT, 256)[BEAT / 2];
    assert!(reference > 0.1 && (after[BEAT / 2] - reference).abs() < 1e-6, "{} {reference}", after[BEAT / 2]);
}

#[test]
fn a_pattern_made_shorter_keeps_the_playhead_inside_it() {
    let mut song = song();
    let (mut renderer, mut controller) = stopped(&song);
    let monitor = renderer.monitor();
    set(&mut controller, &song, Some(PATTERN));
    renderer.handle(LaunchCommand::Play);
    run(&mut renderer, BEAT + BEAT / 4, 250);
    song.contents.iter_mut().find(|c| c.id == PATTERN).unwrap().length = 1.0;
    controller.update(&song).unwrap();
    for _ in 0..20 {
        run(&mut renderer, 250, 250);
        assert!((0.0..1.0).contains(&monitor.beat()), "{}", monitor.beat());
    }
    assert!(renderer.running());
}

#[test]
fn a_pattern_the_project_does_not_have_leaves_the_song_playing() {
    let mut song = song();
    let frames = 2 * BEAT;
    let as_song = heard(&song, None, frames, 256);
    // The song's own content is no pattern, and 99 is nothing.
    for content in [SONG, ContentId(99)] {
        assert_eq!(max_diff(&heard(&song, Some(content), frames, 256), &as_song), 0.0);
    }
    // Taken away while it plays: the song from its marker, still running.
    let (mut renderer, mut controller) = stopped(&song);
    set(&mut controller, &song, Some(PATTERN));
    renderer.handle(LaunchCommand::Play);
    run(&mut renderer, BEAT, 256);
    song.contents.retain(|c| c.id != PATTERN);
    controller.update(&song).unwrap();
    let after = run(&mut renderer, BEAT, 256);
    assert!(renderer.running());
    assert_eq!(max_diff(&after[BEAT / 2..], &as_song[BEAT / 2..BEAT]), 0.0);
}
