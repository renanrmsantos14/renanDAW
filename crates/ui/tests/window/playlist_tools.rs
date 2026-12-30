// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Playlist's tools and gestures: each does what its command does, in one undo step.

use super::*;

/// A placed pattern: row, first beat, length, offset and whether it sounds.
type Place = (usize, f64, f64, f64, bool);

fn places(h: &Harness<'static, App>) -> Vec<Place> {
    let Some(project) = h.state().session().map(|s| s.project()) else { return Vec::new() };
    let rows = project.arrangement.lanes.iter().filter(|l| l.track.is_none());
    let mut all: Vec<Place> = rows
        .enumerate()
        .flat_map(|(row, l)| l.clips.iter().map(move |c| (row, c.start, c.length, c.offset, c.enabled)))
        .collect();
    all.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap_or(std::cmp::Ordering::Equal));
    all
}

/// Where each placed pattern stands: its row and its first beat.
fn stands(h: &Harness<'static, App>) -> Vec<(usize, f64)> {
    places(h).iter().map(|p| (p.0, p.1)).collect()
}

fn at(h: &Harness<'static, App>, row: usize, beat: f32) -> egui::Pos2 {
    let rows = h.get_by_label("Playlist rows").rect();
    rows.min + egui::vec2(104.0 + beat * 24.0, 24.0 + (row as f32 + 0.5) * 44.0)
}

fn button(h: &mut Harness<'static, App>, pos: egui::Pos2, button: egui::PointerButton, pressed: bool) {
    let modifiers = h.ctx.input(|i| i.modifiers);
    h.event(egui::Event::PointerButton { pos, button, pressed, modifiers });
    h.step();
}

/// Presses at `from`, moves to `to` and lets go, with `held` down all along.
fn drag(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2, with: egui::PointerButton, held: Modifiers) {
    h.event(egui::Event::ModifiersChanged(held));
    h.hover_at(from);
    h.step();
    button(h, from, with, true);
    h.hover_at(from.lerp(to, 0.5));
    h.step();
    h.hover_at(to);
    h.step();
    button(h, to, with, false);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

fn left(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
    drag(h, from, to, egui::PointerButton::Primary, Modifiers::NONE);
}

fn click(h: &mut Harness<'static, App>, at: egui::Pos2) {
    left(h, at, at);
}

fn key(h: &mut Harness<'static, App>, key: Key) {
    h.key_press(key);
    h.run();
}

fn label(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_label(name).click();
    h.run();
}

/// The Playlist with one bar-long pattern to place.
fn playlist() -> Harness<'static, App> {
    let mut h = window_with_step(demo_app(), 1.0 / 60.0);
    label(&mut h, "Playlist view");
    label(&mut h, "New pattern");
    h
}

/// With a pattern on row 0's first bar.
fn with_one() -> Harness<'static, App> {
    let mut h = playlist();
    let p = at(&h, 0, 1.0);
    click(&mut h, p);
    assert_eq!(places(&h), [(0, 0.0, 4.0, 0.0, true)]);
    h
}

fn snap(h: &mut Harness<'static, App>, to: &str) {
    label(h, "Playlist snap");
    label(h, to);
}

fn undo(h: &mut Harness<'static, App>) {
    h.state_mut().run(&Action::new("edit.undo", json!({})));
    h.run();
}

#[test]
fn draw_resizes_by_an_edge_and_copies_with_shift() {
    let mut h = with_one();
    // The right edge, a pixel or two inside the block.
    let (from, to) = (at(&h, 0, 3.9), at(&h, 0, 8.0));
    left(&mut h, from, to);
    assert_eq!(places(&h), [(0, 0.0, 8.0, 0.0, true)]);
    let (from, to) = (at(&h, 0, 2.0), at(&h, 1, 10.0));
    drag(&mut h, from, to, egui::PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(stands(&h), [(0, 0.0), (1, 8.0)]);
    undo(&mut h);
    assert_eq!(stands(&h), [(0, 0.0)], "a copy is one step");
}

#[test]
fn paint_repeats_the_pattern_along_the_drag() {
    let mut h = playlist();
    key(&mut h, Key::B);
    let (from, to) = (at(&h, 2, 1.0), at(&h, 2, 13.0));
    left(&mut h, from, to);
    assert_eq!(stands(&h), [(2, 0.0), (2, 4.0), (2, 8.0), (2, 12.0)]);
    undo(&mut h);
    assert_eq!(stands(&h), [], "the whole drag is one step");
}

#[test]
fn delete_and_a_right_drag_take_every_block_crossed() {
    let mut h = playlist();
    key(&mut h, Key::B);
    let (from, to) = (at(&h, 0, 1.0), at(&h, 0, 9.0));
    left(&mut h, from, to);
    assert_eq!(places(&h).len(), 3);
    let (from, to) = (at(&h, 0, 1.0), at(&h, 0, 6.0));
    drag(&mut h, from, to, egui::PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(stands(&h), [(0, 8.0)]);
    undo(&mut h);
    assert_eq!(places(&h).len(), 3);
    key(&mut h, Key::D);
    let (from, to) = (at(&h, 0, 1.0), at(&h, 0, 11.0));
    left(&mut h, from, to);
    assert_eq!(stands(&h), []);
}

#[test]
fn mute_silences_a_block_and_the_rows_switch_all_of_its_own() {
    let mut h = with_one();
    key(&mut h, Key::T);
    let p = at(&h, 0, 2.0);
    click(&mut h, p);
    assert!(!places(&h)[0].4);
    click(&mut h, p);
    assert!(places(&h)[0].4);
    label(&mut h, "Mute row 1");
    assert!(!places(&h)[0].4);
    label(&mut h, "Mute row 1");
    assert!(places(&h)[0].4);
}

#[test]
fn slip_moves_the_contents_and_leaves_the_block() {
    let mut h = with_one();
    snap(&mut h, "Beat");
    key(&mut h, Key::S);
    let (from, to) = (at(&h, 0, 2.0), at(&h, 0, 1.0));
    left(&mut h, from, to);
    let now = places(&h)[0];
    assert_eq!((now.1, now.2), (0.0, 4.0));
    assert_eq!(now.3, 1.0, "dragged left: the contents start a beat later");
}

#[test]
fn slip_works_at_a_snap_as_long_as_the_pattern_and_a_click_slips_nothing() {
    let mut h = with_one();
    key(&mut h, Key::S);
    let (from, to) = (at(&h, 0, 2.0), at(&h, 0, 1.0));
    left(&mut h, from, to);
    assert_eq!(places(&h)[0].3, 1.0, "the snap is a bar, as long as the pattern");
    click(&mut h, to);
    assert_eq!(places(&h)[0].3, 1.0);
}

#[test]
fn slice_cuts_a_block_at_the_pointer() {
    let mut h = with_one();
    snap(&mut h, "Beat");
    key(&mut h, Key::C);
    let p = at(&h, 0, 2.1);
    click(&mut h, p);
    assert_eq!(places(&h), [(0, 0.0, 2.0, 0.0, true), (0, 2.0, 2.0, 2.0, true)]);
}

#[test]
fn slice_cuts_at_a_snap_with_no_line_inside_the_block() {
    let mut h = with_one();
    key(&mut h, Key::C);
    let p = at(&h, 0, 2.1);
    click(&mut h, p);
    assert_eq!(places(&h), [(0, 0.0, 2.0, 0.0, true), (0, 2.0, 2.0, 2.0, true)]);
}

#[test]
fn a_slip_that_moves_nothing_keeps_an_offset_past_the_last_step() {
    let mut h = with_one();
    key(&mut h, Key::S);
    // Dragged far left: as late as a slip goes.
    let (from, to) = (at(&h, 0, 3.0), at(&h, 0, -3.0));
    left(&mut h, from, to);
    assert_eq!(places(&h)[0].3, 3.75, "a sixteenth before the pattern's end");
    snap(&mut h, "Beat");
    let from = at(&h, 0, 2.0);
    left(&mut h, from, from + egui::vec2(5.0, 0.0));
    assert_eq!(places(&h)[0].3, 3.75);
}

#[test]
fn a_drag_straight_down_keeps_a_start_off_the_snap() {
    let mut h = with_one();
    let (from, to) = (at(&h, 0, 1.0), at(&h, 0, 2.5));
    drag(&mut h, from, to, egui::PointerButton::Primary, Modifiers::ALT);
    let (from, to) = (at(&h, 0, 2.0), at(&h, 1, 2.0));
    left(&mut h, from, to);
    assert_eq!(stands(&h), [(1, 1.5)]);
}

#[test]
fn a_selection_moves_and_is_deleted_together() {
    let mut h = playlist();
    for (row, beat) in [(0, 1.0), (1, 5.0)] {
        let p = at(&h, row, beat);
        click(&mut h, p);
    }
    key(&mut h, Key::E);
    let (from, to) = (at(&h, 2, 11.0), at(&h, 0, 1.0));
    left(&mut h, from, to);
    let (from, to) = (at(&h, 0, 2.0), at(&h, 1, 6.0));
    left(&mut h, from, to);
    assert_eq!(stands(&h), [(1, 4.0), (2, 8.0)]);
    key(&mut h, Key::Delete);
    assert_eq!(stands(&h), []);
    undo(&mut h);
    assert_eq!(places(&h).len(), 2, "one step");
}

#[test]
fn p_is_the_draw_tool_while_the_playlist_has_the_keys() {
    let mut h = playlist();
    key(&mut h, Key::D);
    key(&mut h, Key::P);
    let p = at(&h, 0, 1.0);
    click(&mut h, p);
    assert_eq!(places(&h).len(), 1);
}

#[test]
fn a_row_is_renamed_by_a_double_click_on_its_name() {
    let mut h = with_one();
    let name = h.get_by_label("Name of row 1: Row 1").rect().center();
    double_click_at(&mut h, name);
    h.get_by_label("Row name").type_text("Drums");
    h.run();
    key(&mut h, Key::Enter);
    assert!(h.query_by_label("Name of row 1: Drums").is_some());
}

#[test]
fn a_pattern_dragged_from_the_picker_lands_where_it_is_let_go() {
    let mut h = playlist();
    let from = h
        .query_all_by_label_contains("Pattern ")
        .rfind(|n| format!("{n:?}").contains("label: \"Pattern "))
        .map(|n| n.rect().center())
        .expect("a pattern");
    let to = at(&h, 3, 9.0);
    left(&mut h, from, to);
    assert_eq!(stands(&h), [(3, 8.0)]);
}

#[test]
fn alt_turns_snap_off_for_a_gesture() {
    let mut h = with_one();
    let (from, to) = (at(&h, 0, 1.0), at(&h, 0, 2.5));
    drag(&mut h, from, to, egui::PointerButton::Primary, Modifiers::ALT);
    assert_eq!(stands(&h), [(0, 1.5)]);
}

#[test]
fn ctrl_drag_picks_blocks_in_any_tool() {
    let mut h = with_one();
    let p = at(&h, 1, 5.0);
    click(&mut h, p);
    let (from, to) = (at(&h, 2, 11.0), at(&h, 0, 1.0));
    drag(&mut h, from, to, egui::PointerButton::Primary, Modifiers::COMMAND);
    key(&mut h, Key::Delete);
    assert_eq!(stands(&h), []);
}

#[test]
fn ctrl_wheel_zooms_about_the_pointer() {
    let mut h = with_one();
    let block =
        |h: &Harness<'static, App>| h.query_all_by_label_contains("row 1 beat 0").next().map(|n| n.rect().width());
    let before = block(&h).expect("the placed block");
    let p = at(&h, 0, 2.0);
    h.hover_at(p);
    h.step();
    h.event(egui::Event::Zoom(2.0));
    h.run();
    let after = block(&h).expect("the placed block");
    // Wider, and part of it scrolled off so that beat 2 stays under the pointer.
    assert!(after > before * 1.4, "{before} -> {after}");
}

#[test]
fn the_letters_are_the_computer_keyboards_while_it_is_on() {
    let mut h = with_one();
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
    key(&mut h, Key::D);
    let p = at(&h, 1, 1.0);
    click(&mut h, p);
    assert_eq!(places(&h).len(), 2, "still the Draw tool");
}

#[test]
fn a_narrow_window_keeps_one_line_of_tools_and_puts_the_rest_in_a_menu() {
    let mut h = playlist();
    let title = h.get_by_label("Playlist window").rect();
    assert!(h.query_by_label("More Playlist tools").is_none(), "all fit");
    // The tools stand in the title bar, and the grid starts right under it.
    assert!(title.contains_rect(h.get_by_label("Draw tool").rect()));
    assert!(h.get_by_label("Playlist rows").rect().top() - title.bottom() < 4.0);

    h.set_size(egui::vec2(470.0, 600.0));
    h.run();
    let title = h.get_by_label("Playlist window").rect();
    let more = h.get_by_label("More Playlist tools").rect();
    assert!(title.contains_rect(more), "{title:?} {more:?}");
    assert!(title.contains_rect(h.get_by_label("Draw tool").rect()));
    assert!(h.query_by_label("Zoom in").is_none());
    label(&mut h, "More Playlist tools");
    assert!(h.query_by_label("Zoom in").is_some(), "the zoom is in the menu");
    label(&mut h, "Step");
    label(&mut h, "More Playlist tools");
    assert!(h.query_by_label("Make unique").is_none(), "the pattern is used by no block");
}

/// The Playlist with a player, and its renderer, run by hand.
#[allow(clippy::expect_used)] // a test helper outside a #[test] function
fn playing() -> (Harness<'static, App>, renandaw_engine::Renderer) {
    let project = demo_project();
    let pool = renandaw_engine::AudioPool::new();
    let mut renderer =
        renandaw_engine::Renderer::stopped(&project, &pool, 48_000, renandaw_session::devices()).expect("a renderer");
    let mut session = Session::new(project);
    session.attach_player(renandaw_session::Player::new(renderer.controller(), None));
    let mut app = demo_app();
    app.set_session(session, &[]);
    let mut h = window_with_step(app, 1.0 / 60.0);
    label(&mut h, "Playlist view");
    label(&mut h, "New pattern");
    (h, renderer)
}

/// Lets the renderer play a few blocks and the window show it.
fn run_engine(h: &mut Harness<'static, App>, renderer: &mut renandaw_engine::Renderer) {
    let mut out = [0.0f32; 512];
    for _ in 0..4 {
        renderer.process(&mut out);
    }
    h.run_steps(20);
}

#[test]
fn the_block_under_the_playhead_is_lit_only_while_the_song_plays() {
    let (mut h, mut renderer) = playing();
    for beat in [1.0, 9.0] {
        let pos = at(&h, 0, beat);
        click(&mut h, pos);
    }
    run_engine(&mut h, &mut renderer);
    let lit = |h: &Harness<'static, App>| h.query_all_by_label_contains(", playing").count();
    assert_eq!(lit(&h), 0, "stopped");
    h.key_press(Key::Space);
    h.run_steps(2);
    run_engine(&mut h, &mut renderer);
    assert_eq!(lit(&h), 1, "the first block, not the later one");
    assert!(h.query_by_label_contains("beat 0, playing").is_some());
    h.key_press(Key::Space);
    h.run_steps(2);
    run_engine(&mut h, &mut renderer);
    assert_eq!(lit(&h), 0);
}
