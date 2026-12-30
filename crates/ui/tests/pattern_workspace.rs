// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workspace's patterns: the picker and the Pattern/Song switch of the control bar, their keys,
//! and the Channel Rack.

#![allow(clippy::unwrap_used, clippy::panic)] // test helpers outside #[test] functions

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use renandaw_engine::model::{ClipContent, LaneData, Project};
use renandaw_session::Session;
use renandaw_ui::demo::demo_project;
use renandaw_ui::kit::widgets::Action;
use renandaw_ui::{App, Status};
use serde_json::json;

use super::window::{demo_app, window_with_step};

type Window = Harness<'static, App>;

fn project(h: &Window) -> &Project {
    h.state().session().unwrap().project()
}

fn patterns(h: &Window) -> Vec<&ClipContent> {
    project(h).contents.iter().filter(|c| c.is_pattern()).collect()
}

/// The note times of the lane `lane` of the pattern `pattern`, by place.
fn times(h: &Window, pattern: usize, lane: usize) -> Vec<f64> {
    let LaneData::Notes(notes) = &patterns(h)[pattern].lanes[lane].data else { panic!("notes") };
    notes.iter().map(|n| n.time).collect()
}

fn press(h: &mut Window, key: Key) {
    h.key_press(key);
    h.run();
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn has(h: &Window, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

/// The first track's name, which names its row.
fn first(h: &Window) -> String {
    project(h).tracks[0].name.clone()
}

/// The demo with the Channel Rack window open on a new, never placed pattern.
fn rack() -> Window {
    let mut h = window_with_step(demo_app(), 1.0 / 60.0);
    press(&mut h, Key::F6);
    press(&mut h, Key::F4);
    h
}

/// Presses `button` at `from`, moves to `to` and lets go.
fn drag(h: &mut Window, button: PointerButton, from: Pos2, to: Pos2) {
    let modifiers = Modifiers::NONE;
    h.hover_at(from);
    h.step();
    h.event(Event::PointerButton { pos: from, button, pressed: true, modifiers });
    h.step();
    for part in [0.5, 1.0] {
        h.hover_at(from + (to - from) * part);
        h.step();
    }
    h.event(Event::PointerButton { pos: to, button, pressed: false, modifiers });
    h.run();
}

#[test]
fn f4_makes_an_empty_pattern_and_the_picker_and_keys_move_between_them() {
    let mut h = rack();
    press(&mut h, Key::F4);
    let names: Vec<String> = patterns(&h).iter().map(|p| p.name.clone()).collect();
    assert_eq!(names.len(), 2);
    assert!(has(&h, &format!("Current pattern {}", names[1])), "the new one is picked");
    press(&mut h, Key::Plus);
    assert!(has(&h, &format!("Current pattern {}", names[0])), "+ goes round to the first");
    press(&mut h, Key::Minus);
    assert!(has(&h, &format!("Current pattern {}", names[1])));
    click(&mut h, "Previous pattern");
    assert!(has(&h, &format!("Current pattern {}", names[0])));
    click(&mut h, &format!("Current pattern {}", names[0]));
    click(&mut h, &names[1]);
    assert!(has(&h, &format!("Current pattern {}", names[1])), "picked from the list");
    click(&mut h, "New empty pattern");
    assert_eq!(patterns(&h).len(), 3);
}

#[test]
fn f2_renames_the_current_pattern_in_the_control_bar() {
    let mut h = rack();
    let before = patterns(&h)[0].name.clone();
    press(&mut h, Key::F2);
    h.event(Event::Text("Verse".into()));
    h.run();
    press(&mut h, Key::Enter);
    assert_eq!(patterns(&h)[0].name, "Verse");
    press(&mut h, Key::F2);
    h.event(Event::Text("Other".into()));
    h.run();
    press(&mut h, Key::Escape);
    assert_eq!(patterns(&h)[0].name, "Verse", "Escape keeps the name");
    assert_ne!(before, "Verse");
}

#[test]
fn a_mode_that_cannot_start_leaves_the_switch_on_song_and_says_why() {
    let mut h = rack();
    let checked =
        |h: &Window| h.get_by_label("Pattern mode").accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    press(&mut h, Key::L);
    assert!(!checked(&h), "no audio engine: nothing plays the pattern");
    assert!(matches!(h.state().status(), Status::Error(e) if !e.is_empty()), "the status bar says so");
}

/// [`rack`] with an engine, which Pattern mode needs.
fn played_rack() -> Window {
    let mut app = demo_app();
    let mut renderer = renandaw_engine::Renderer::stopped(
        &demo_project(),
        &renandaw_engine::AudioPool::new(),
        48_000,
        renandaw_session::devices(),
    )
    .unwrap();
    let mut session = Session::new(demo_project());
    session.attach_player(renandaw_session::Player::new(renderer.controller(), None));
    app.set_session(session, &[]);
    let mut h = window_with_step(app, 1.0 / 60.0);
    press(&mut h, Key::F6);
    press(&mut h, Key::F4);
    h
}

#[test]
fn pattern_mode_follows_the_current_pattern() {
    let mut h = played_rack();
    let playing = |h: &Window| h.state().session().unwrap().playing_pattern();
    press(&mut h, Key::L);
    assert_eq!(playing(&h), Some(patterns(&h)[0].id));
    press(&mut h, Key::F4);
    assert_eq!(playing(&h), Some(patterns(&h)[1].id), "the new pattern is what plays");
    press(&mut h, Key::Minus);
    assert_eq!(playing(&h), Some(patterns(&h)[0].id));
    click(&mut h, "Song mode");
    assert_eq!(playing(&h), None);
}

#[test]
fn a_left_drag_turns_steps_on_and_a_right_drag_off_each_one_undo_step() {
    let mut h = rack();
    let name = first(&h);
    let step = |h: &Window, n: usize| h.get_by_label(&format!("{name} step {n}")).rect().center();
    let (from, to) = (step(&h, 1), step(&h, 6));
    drag(&mut h, PointerButton::Primary, from, to);
    assert_eq!(times(&h, 0, 0), [0.0, 0.25, 0.5, 0.75, 1.0, 1.25], "a fast drag skips none");
    let (from, to) = (step(&h, 2), step(&h, 3));
    drag(&mut h, PointerButton::Secondary, from, to);
    assert_eq!(times(&h, 0, 0), [0.0, 0.75, 1.0, 1.25]);
    h.state_mut().run(&Action::new("edit.undo", json!({})));
    h.run();
    assert_eq!(times(&h, 0, 0).len(), 6, "the right drag is one step");
    h.state_mut().run(&Action::new("edit.undo", json!({})));
    h.run();
    assert_eq!(times(&h, 0, 0), [] as [f64; 0], "and so is the left one");
}

#[test]
fn the_rows_mute_and_the_header_sets_the_length() {
    let mut h = rack();
    let name = first(&h);
    click(&mut h, &format!("Mute {name}"));
    let track = project(&h).tracks[0].id;
    assert!(project(&h).channel_of_track(track).unwrap().mute);
    click(&mut h, &format!("Unmute {name}"));
    assert!(!project(&h).channel_of_track(track).unwrap().mute);
    let id = patterns(&h)[0].id.0;
    h.state_mut().run(&Action::new("pattern.setLength", json!({ "pattern": id, "steps": 32 })));
    h.run();
    assert!(has(&h, &format!("{name} step 32")));
}

#[test]
fn notes_steps_cannot_show_are_a_miniature_that_opens_the_piano_roll_of_the_unplaced_pattern() {
    let mut h = rack();
    let name = first(&h);
    let (pattern, track) = (patterns(&h)[0].id.0, project(&h).tracks[0].id.0);
    let note = json!({ "time": 0.1, "length": 1.5, "key": 60 });
    let add = json!({ "pattern": pattern, "track": track, "notes": [note] });
    h.state_mut().run(&Action::new("note.add", add));
    h.run();
    assert!(!has(&h, &format!("{name} step 1")));
    click(&mut h, &format!("{name} notes"));
    assert!(has(&h, "Piano Roll window"));
    assert!(!has(&h, "No pattern is open"));
    assert_eq!(h.state().selected_clip(), None, "it was never placed");
}

#[test]
fn f7_opens_the_piano_roll_on_a_pattern_never_placed_and_its_edits_reach_the_pattern() {
    let mut h = rack();
    press(&mut h, Key::F7);
    assert!(has(&h, "Piano Roll window"));
    let address = h.state().piano_roll_address().unwrap();
    assert_eq!(address["pattern"], patterns(&h)[0].id.0);
}

#[test]
fn a_right_click_on_a_name_renames_the_track() {
    let mut h = rack();
    let name = first(&h);
    h.get_by_label(&format!("Channel {name}")).click_secondary();
    h.run();
    click(&mut h, "Track name");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label("Track name").type_text("Low drum");
    h.run();
    press(&mut h, Key::Enter);
    assert_eq!(project(&h).tracks[0].name, "Low drum");
}

#[test]
fn a_rack_without_patterns_offers_a_new_one() {
    let mut h = window_with_step(demo_app(), 1.0 / 60.0);
    press(&mut h, Key::F6);
    // The Playlist window offers one too; either makes it.
    h.get_all_by_label("New pattern").next().unwrap().click();
    h.run();
    assert_eq!(patterns(&h).len(), 1);
    assert!(has(&h, &format!("{} step 16", first(&h))));
}

#[test]
fn a_click_on_a_name_shows_the_tracks_instrument() {
    let mut h = rack();
    let track = &project(&h).tracks[1];
    let (id, name) = (track.id, track.name.clone());
    click(&mut h, &format!("Channel {name}"));
    assert_eq!(h.state().selected_tracks(), [id]);
}

#[test]
fn the_names_menu_opens_the_color_window() {
    let mut h = rack();
    let name = first(&h);
    h.get_by_label(&format!("Channel {name}")).click_secondary();
    h.run();
    click(&mut h, "Color…");
    assert!(has(&h, "Hex color"));
}

#[test]
fn a_drag_on_swing_is_one_undo_step() {
    let mut h = rack();
    let before = project(&h).transport.swing;
    let slider = h.get_by_label_contains("Swing: ").rect();
    drag(&mut h, PointerButton::Primary, slider.left_center() + egui::vec2(4.0, 0.0), slider.right_center());
    assert!(project(&h).transport.swing > before);
    h.state_mut().run(&Action::new("edit.undo", json!({})));
    h.run();
    assert_eq!(project(&h).transport.swing, before);
}

#[test]
fn a_drag_on_steps_sets_the_length_in_one_undo_step() {
    let mut h = rack();
    let before = patterns(&h)[0].length;
    let field = h.get_by_label("Pattern length in steps").rect().center();
    drag(&mut h, PointerButton::Primary, field, field + egui::vec2(60.0, 0.0));
    assert!(patterns(&h)[0].length > before, "{:?}", h.state().status());
    h.state_mut().run(&Action::new("edit.undo", json!({})));
    h.run();
    assert_eq!(patterns(&h)[0].length, before);
}

#[test]
fn the_edit_keys_reach_the_notes_of_a_pattern_never_placed() {
    let mut h = rack();
    let (pattern, track) = (patterns(&h)[0].id.0, project(&h).tracks[0].id.0);
    let notes = json!([{ "time": 0.1, "length": 0.5, "key": 60 }, { "time": 1.1, "length": 0.5, "key": 62 }]);
    h.state_mut().run(&Action::new("note.add", json!({ "pattern": pattern, "track": track, "notes": notes })));
    h.run();
    let notes = format!("{} notes", first(&h));
    click(&mut h, &notes);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::U);
    h.run();
    assert_eq!(times(&h, 0, 0), [0.0, 1.0], "quantized");
    press(&mut h, Key::Delete);
    assert!(times(&h, 0, 0).is_empty(), "deleted");
}

#[test]
fn a_pattern_never_placed_has_no_scale_to_fold_to() {
    let mut h = rack();
    press(&mut h, Key::F7);
    let fold = h.state().piano_roll().fold;
    // The window's header keeps the row toggles in its More menu.
    click(&mut h, "More");
    click(&mut h, "Scale");
    assert_eq!(h.state().piano_roll().fold, fold, "nothing to fold to, and no fold left for the next clip");
    assert!(project(&h).contents.iter().all(|c| c.scale.is_none()));
}

#[test]
fn a_typed_length_arrives_whole() {
    let mut h = rack();
    h.get_by_label("Pattern length in steps").click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    for digit in ["3", "2"] {
        h.event(egui::Event::Text(digit.into()));
        h.run();
        assert_eq!(patterns(&h)[0].length, 4.0, "nothing changes while it is typed");
    }
    press(&mut h, Key::Enter);
    assert_eq!(patterns(&h)[0].length, 8.0);
}

#[test]
fn leaving_the_workspace_turns_pattern_mode_off() {
    let mut h = played_rack();
    let pattern = patterns(&h)[0].id.0;
    h.state_mut().run(&Action::new("transport.setPatternMode", json!({ "on": true, "pattern": pattern })));
    h.run();
    assert!(h.state().session().unwrap().playing_pattern().is_some(), "{:?}", h.state().status());
    click(&mut h, "Arrangement view");
    assert!(h.state().session().unwrap().playing_pattern().is_none(), "its switch is not in the full views");
}

#[test]
fn in_pattern_mode_the_playlists_ruler_moves_nothing_and_says_why() {
    let mut h = played_rack();
    press(&mut h, Key::F5);
    let ruler = h.get_by_label("Playlist rows").rect().min + egui::vec2(200.0, 6.0);
    let hinted = |h: &Window| matches!(h.state().status(), Status::Hint(words) if words.contains("Switch to Song"));
    drag(&mut h, PointerButton::Primary, ruler, ruler);
    assert!(!hinted(&h), "in Song mode it moves the playhead");
    press(&mut h, Key::L);
    drag(&mut h, PointerButton::Primary, ruler, ruler);
    assert!(hinted(&h), "{:?}", h.state().status());
}

#[test]
fn a_device_pressed_beside_the_piano_roll_takes_the_edit_keys() {
    let mut h = rack();
    let (pattern, track) = (patterns(&h)[0].id.0, project(&h).tracks[0].id);
    let notes = json!([{ "time": 0.1, "length": 0.5, "key": 60 }]);
    h.state_mut().run(&Action::new("note.add", json!({ "pattern": pattern, "track": track.0, "notes": notes })));
    h.state_mut().run(&Action::new("device.add", json!({ "track": track.0, "id": "utility" })));
    h.run();
    let name = first(&h);
    click(&mut h, &format!("Channel {name}"));
    click(&mut h, &format!("{name} notes"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    let devices = |h: &Window| project(h).channel_of_track(track).unwrap().devices.len();
    let before = devices(&h);
    click(&mut h, "Device Utility");
    press(&mut h, Key::Delete);
    assert_eq!(times(&h, 0, 0).len(), 1, "the selected note stays");
    assert_eq!(devices(&h), before - 1, "the device pressed is the one removed");
    let title = h.get_by_label("Piano Roll window").rect().left_center() + egui::vec2(15.0, 0.0);
    drag(&mut h, PointerButton::Primary, title, title);
    press(&mut h, Key::Delete);
    assert!(times(&h, 0, 0).is_empty(), "a press on the title bar gives the keys back to the notes");
}
