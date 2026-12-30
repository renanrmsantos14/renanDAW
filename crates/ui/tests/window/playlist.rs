// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Playlist (patterns placed on free rows) and the channel rack: the pointer's edits, and
//! the switch between the Playlist and the Arrangement.

use super::*;

/// Where each placed pattern stands: its row and its first beat.
fn places(h: &Harness<'static, App>) -> Vec<(usize, f64)> {
    let Some(project) = h.state().session().map(|s| s.project()) else { return Vec::new() };
    let rows = project.arrangement.lanes.iter().filter(|l| l.track.is_none());
    rows.enumerate().flat_map(|(row, l)| l.clips.iter().map(move |c| (row, c.start))).collect()
}

/// A point of the Playlist: `beat` on `row` (24 points a beat, after the rows' names and the ruler).
fn at(h: &Harness<'static, App>, row: usize, beat: f32) -> egui::Pos2 {
    let rows = h.get_by_label("Playlist rows").rect();
    rows.min + egui::vec2(104.0 + beat * 24.0, 24.0 + (row as f32 + 0.5) * 44.0)
}

fn press(h: &mut Harness<'static, App>, at: egui::Pos2, button: egui::PointerButton) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run();
}

fn playlist() -> Harness<'static, App> {
    let mut h = window_with_step(demo_app(), 1.0 / 60.0);
    h.get_by_label("Playlist view").click();
    h.run();
    h.get_by_label("New pattern").click();
    h.run();
    h
}

#[test]
fn a_click_places_a_pattern_a_drag_moves_it_and_a_right_click_takes_it_away() {
    let mut h = playlist();
    let to = at(&h, 1, 5.0);
    press(&mut h, to, egui::PointerButton::Primary);
    assert_eq!(places(&h), [(1, 4.0)], "placed on the bar under the pointer");

    let (from, to) = (at(&h, 1, 5.0), at(&h, 2, 9.0));
    h.hover_at(from);
    h.drag_at(from);
    h.step();
    h.hover_at(to);
    h.step();
    h.step();
    h.drop_at(to);
    h.run();
    assert_eq!(places(&h), [(2, 8.0)]);

    press(&mut h, to, egui::PointerButton::Secondary);
    assert_eq!(places(&h), []);
}

#[test]
fn a_click_on_a_placed_pattern_selects_it_and_a_double_click_opens_it() {
    let mut h = playlist();
    let to = at(&h, 0, 1.0);
    press(&mut h, to, egui::PointerButton::Primary);
    press(&mut h, to, egui::PointerButton::Primary);
    assert_eq!(places(&h), [(0, 0.0)], "the second click places nothing");
    assert!(h.state().session().unwrap().selected_clip().is_some());
    assert!(h.query_by_label("Piano Roll window").is_none(), "one click only selects");
    // Far enough from the last click in the window's own clock to be a new one.
    h.input_mut().time = Some(h.ctx.input(|i| i.time) + 2.0);
    h.step();
    press(&mut h, to, egui::PointerButton::Primary);
    press(&mut h, to, egui::PointerButton::Primary);
    assert!(h.query_by_label("Piano Roll window").is_some(), "a double click opens the Piano Roll");
    assert!(h.query_by_label("Playlist rows").is_some());
}

#[test]
fn the_playlist_and_the_arrangement_take_each_others_place() {
    let mut h = playlist();
    assert_eq!(h.state().view(), View::Arrangement);
    h.get_by_label("Arrangement view").click();
    h.run();
    assert_eq!(h.state().view(), View::Arrangement);
    assert!(h.query_by_label("Playlist rows").is_none());
    h.get_by_label("Playlist view").click();
    h.run();
    assert!(h.query_by_label("Playlist rows").is_some());
}

#[test]
fn a_step_of_the_channel_rack_goes_on_with_a_left_click_and_off_with_a_right_one() {
    let mut app = demo_app();
    let track = app.session().unwrap().project().tracks[0].clone();
    app.run(&Action::new("pattern.create", json!({ "tracks": [track.id.0] })));
    let mut h = window(app);
    let label = format!("{} step 5", track.name);
    let notes = |h: &Harness<'static, App>| {
        let project = h.state().session().unwrap().project();
        let pattern = project.contents.iter().find(|c| c.is_pattern()).unwrap();
        let renandaw_engine::model::LaneData::Notes(notes) = &pattern.lanes[0].data else { panic!("notes") };
        notes.iter().map(|n| n.time).collect::<Vec<_>>()
    };
    h.get_by_label(&label).click();
    h.run();
    assert_eq!(notes(&h), [1.0]);
    h.get_by_label(&label).click();
    h.run();
    assert_eq!(notes(&h), [1.0], "a second left click leaves it on");
    let at = h.get_by_label(&label).rect().center();
    press(&mut h, at, egui::PointerButton::Secondary);
    assert_eq!(notes(&h), [] as [f64; 0]);
}

#[test]
fn a_block_dropped_outside_the_rows_stays_where_it_was() {
    let mut h = playlist();
    let from = at(&h, 1, 1.0);
    press(&mut h, from, egui::PointerButton::Primary);
    let outside = egui::pos2(h.get_by_label("Playlist rows").rect().left() - 60.0, from.y);
    h.hover_at(from);
    h.drag_at(from);
    h.step();
    h.hover_at(outside);
    h.step();
    h.drop_at(outside);
    h.run();
    assert_eq!(places(&h), [(1, 0.0)]);
}

#[test]
fn delete_in_the_playlist_takes_the_block_and_nothing_of_the_hidden_arrangement() {
    let mut h = window_with_step(demo_app(), 1.0 / 60.0);
    h.get_by_label("Playlist view").click();
    h.run();
    h.get_by_label("New pattern").click();
    h.run();
    let tracks = h.state().session().unwrap().project().tracks.len();
    let to = at(&h, 0, 1.0);
    press(&mut h, to, egui::PointerButton::Primary);
    press(&mut h, to, egui::PointerButton::Primary);
    h.state_mut().queue_action("selection.delete");
    h.run();
    assert_eq!(places(&h), []);
    h.state_mut().queue_action("selection.delete");
    h.run();
    assert_eq!(h.state().session().unwrap().project().tracks.len(), tracks);
}

#[test]
fn drawing_the_rack_changes_no_volume() {
    let mut app = demo_app();
    let track = app.session().unwrap().project().tracks[0].id;
    app.run(&Action::new("pattern.create", json!({ "tracks": [track.0] })));
    app.run(&Action::new("track.setVolume", json!({ "tracks": [track.0], "db": "-inf" })));
    let mut h = window(app);
    h.run();
    let project = h.state().session().unwrap().project();
    assert_eq!(project.channel_of_track(track).unwrap().volume, 0.0);
}
