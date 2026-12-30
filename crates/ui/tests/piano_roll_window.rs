// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Piano Roll window: its one-line header, the tool letters and each gesture of the tools, on a
//! pattern never placed.

#![allow(clippy::unwrap_used, clippy::panic)] // test helpers outside #[test] functions

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use renandaw_engine::model::{LaneData, Note};
use renandaw_ui::App;
use renandaw_ui::detail::piano_roll::Tool;
use renandaw_ui::kit::widgets::Action;
use renandaw_ui::settings::keymap::Preset;
use serde_json::json;

use super::window::{demo_app, window_with_step};

type Window = Harness<'static, App>;

/// The demo with the Piano Roll window open on a new, never placed pattern.
fn roll() -> Window {
    let mut h = window_with_step(demo_app(), 1.0 / 60.0);
    for key in [Key::F6, Key::F4, Key::F7] {
        press(&mut h, key);
    }
    h
}

fn press(h: &mut Window, key: Key) {
    h.key_press(key);
    h.run();
}

fn command(h: &mut Window, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    h.run();
}

/// Every note of the unplaced pattern.
fn notes(h: &Window) -> Vec<Note> {
    let project = h.state().session().unwrap().project();
    let pattern = project.contents.iter().find(|c| c.is_pattern()).unwrap();
    pattern
        .lanes
        .iter()
        .filter_map(|lane| match &lane.data {
            LaneData::Notes(notes) => Some(notes.to_vec()),
            LaneData::Audio(_) => None,
        })
        .flatten()
        .collect()
}

fn grid(h: &Window) -> Rect {
    h.get_by_label_contains("Piano roll,").rect()
}

/// A point of the grid, `across` and `down` it as parts of its size.
fn spot(h: &Window, across: f32, down: f32) -> Pos2 {
    let grid = grid(h);
    grid.min + grid.size() * vec2(across, down)
}

fn note_rects(h: &Window) -> Vec<Rect> {
    let mut rects: Vec<Rect> = h.query_all_by_label_contains("Note ").map(|node| node.rect()).collect();
    rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
    rects
}

fn pointer(h: &mut Window, pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) {
    h.event(Event::PointerButton { pos, button, pressed, modifiers });
    h.step();
}

/// Presses `button` at `from`, moves to `to` and lets go, with `modifiers` held.
fn drag_with(h: &mut Window, button: PointerButton, from: Pos2, to: Pos2, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.hover_at(from);
    h.step();
    pointer(h, from, button, true, modifiers);
    for step in 1..=8 {
        h.hover_at(from + (to - from) * (step as f32 / 8.0));
        h.step();
    }
    pointer(h, to, button, false, modifiers);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

fn drag(h: &mut Window, from: Pos2, to: Pos2) {
    drag_with(h, PointerButton::Primary, from, to, Modifiers::NONE);
}

fn click(h: &mut Window, at: Pos2, button: PointerButton) {
    drag_with(h, button, at, at, Modifiers::NONE);
}

/// Three notes drawn left to right, and their boxes.
fn three(h: &mut Window) -> Vec<Rect> {
    for (across, down) in [(0.1, 0.4), (0.3, 0.5), (0.5, 0.6)] {
        let at = spot(h, across, down);
        click(h, at, PointerButton::Primary);
    }
    assert_eq!(notes(h).len(), 3);
    note_rects(h)
}

fn tool(h: &Window) -> Tool {
    h.state().piano_roll().tool
}

#[test]
fn the_window_opens_with_the_draw_tool_and_names_the_pattern_and_the_track() {
    let h = roll();
    assert_eq!(tool(&h), Tool::Draw);
    let project = h.state().session().unwrap().project();
    let pattern = project.contents.iter().find(|c| c.is_pattern()).unwrap().name.clone();
    assert!(h.query_by_label(&format!("Piano roll pattern {pattern}")).is_some());
    let track = format!("Piano roll track: {}", project.tracks[0].name);
    assert!(h.query_by_label(&track).is_some());
    assert!(h.query_by_label_contains("Lane: Velocity").is_some());
}

#[test]
fn each_tool_has_its_letter() {
    let mut h = roll();
    let letters = [
        (Key::E, Tool::Select),
        (Key::P, Tool::Draw),
        (Key::B, Tool::Paint),
        (Key::D, Tool::Erase),
        (Key::C, Tool::Slice),
        (Key::T, Tool::Mute),
        (Key::Z, Tool::Zoom),
    ];
    for (key, expected) in letters {
        press(&mut h, key);
        assert_eq!(tool(&h), expected, "{key:?}");
    }
}

#[test]
fn with_the_computer_keyboard_on_letters_play_and_do_not_switch_tools() {
    let mut h = roll();
    command(&mut h, Key::K);
    for key in [Key::E, Key::B, Key::D, Key::T, Key::Z] {
        press(&mut h, key);
        assert_eq!(tool(&h), Tool::Draw, "{key:?}");
    }
    command(&mut h, Key::K);
    press(&mut h, Key::E);
    assert_eq!(tool(&h), Tool::Select);
}

#[test]
fn draw_adds_moves_and_resizes_one_undo_step_each() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let drawn = notes(&h);
    assert_eq!(drawn.len(), 1);
    let note = note_rects(&h)[0];

    let across = grid(&h).width() * 0.25;
    drag(&mut h, note.center(), note.center() + vec2(across, 0.0));
    let moved = notes(&h);
    assert!(moved[0].time > drawn[0].time, "{moved:?}");
    assert_eq!(moved[0].duration, drawn[0].duration);
    command(&mut h, Key::Z);
    assert_eq!(notes(&h)[0].time, drawn[0].time, "one step");

    let note = note_rects(&h)[0];
    let edge = pos2(note.right() - 2.0, note.center().y);
    drag(&mut h, edge, edge + vec2(across, 0.0));
    assert!(notes(&h)[0].duration > drawn[0].duration, "{:?}", notes(&h));
    command(&mut h, Key::Z);
    assert_eq!(notes(&h)[0].duration, drawn[0].duration);
}

#[test]
fn a_right_click_deletes_and_a_right_drag_deletes_every_note_crossed() {
    let mut h = roll();
    let rects = three(&mut h);
    click(&mut h, rects[0].center(), PointerButton::Secondary);
    assert_eq!(notes(&h).len(), 2);
    drag_with(&mut h, PointerButton::Secondary, rects[1].center(), rects[2].center(), Modifiers::NONE);
    assert_eq!(notes(&h).len(), 0);
    command(&mut h, Key::Z);
    assert_eq!(notes(&h).len(), 2, "the drag was one step");
}

#[test]
fn ctrl_drag_selects_with_the_draw_tool() {
    let mut h = roll();
    three(&mut h);
    let (from, to) = (spot(&h, 0.02, 0.2), spot(&h, 0.95, 0.9));
    drag_with(&mut h, PointerButton::Primary, from, to, Modifiers::COMMAND);
    assert_eq!(h.state().piano_roll().selected.len(), 3);
    assert_eq!(notes(&h).len(), 3, "nothing drawn");
}

#[test]
fn alt_and_the_wheel_over_a_note_change_its_velocity_in_one_step() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let before = notes(&h)[0].velocity;
    let at = note_rects(&h)[0].center();
    h.hover_at(at);
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    h.run();
    for _ in 0..3 {
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            modifiers: Modifiers::ALT,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        h.run();
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert!(notes(&h)[0].velocity < before, "{} {before}", notes(&h)[0].velocity);
    command(&mut h, Key::Z);
    assert_eq!(notes(&h)[0].velocity, before, "one step for three notches");
}

#[test]
fn a_turn_of_the_wheel_still_held_goes_to_its_pattern_when_the_window_closes() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let before = notes(&h)[0].velocity;
    let at = note_rects(&h)[0].center();
    h.hover_at(at);
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    h.run();
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        modifiers: Modifiers::ALT,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run();
    press(&mut h, Key::F7);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert!(notes(&h)[0].velocity < before, "{} {before}", notes(&h)[0].velocity);
}

#[test]
fn the_wheel_that_zooms_edits_no_note() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let before = notes(&h)[0].velocity;
    let at = note_rects(&h)[0].center();
    h.hover_at(at);
    let held = Modifiers::ALT | Modifiers::COMMAND;
    h.event(Event::ModifiersChanged(held));
    h.run();
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        modifiers: held,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run();
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert_eq!(notes(&h)[0].velocity, before);
}

#[test]
fn a_double_right_click_on_a_patterns_faint_note_opens_its_track() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let project = h.state().session().unwrap().project();
    let pattern = project.contents.iter().find(|c| c.is_pattern()).unwrap();
    let edited = pattern
        .lanes
        .iter()
        .filter(|lane| matches!(&lane.data, LaneData::Notes(n) if !n.is_empty()))
        .find_map(|lane| lane.target)
        .unwrap();
    let first = project.shown_track_name(edited);
    let other = project.tracks.iter().find(|t| t.id != edited).unwrap().clone();
    let pattern = pattern.id.0;
    let note = notes(&h)[0].clone();
    // Another track plays on the same key, a beat later.
    let added = json!([{ "time": note.time + 1.0, "length": note.duration, "key": note.key }]);
    let params = json!({ "pattern": pattern, "track": other.id.0, "notes": added });
    h.state_mut().run(&Action::new("note.add", params));
    h.run();
    let mine = note_rects(&h)[0];
    let beat = h.state().piano_roll().beat_width;
    let at = pos2(mine.left() + beat * (1.0 + note.duration as f32 / 2.0), mine.center().y);
    h.hover_at(at);
    // Past egui's double-click delay, so the clicks that drew the note do not count with these.
    for _ in 0..30 {
        h.step();
    }
    for pressed in [true, false, true, false] {
        pointer(&mut h, at, PointerButton::Secondary, pressed, Modifiers::NONE);
    }
    h.run();
    assert!(h.query_by_label(&format!("Piano roll track: {first}")).is_none());
    assert!(h.query_by_label(&format!("Piano roll track: {}", other.name)).is_some());
    assert_eq!(note_rects(&h).len(), 1, "that track's note is edited");
}

#[test]
fn the_paint_delete_and_mute_tools_work_on_a_pattern_never_placed() {
    let mut h = roll();
    press(&mut h, Key::B);
    let (from, to) = (spot(&h, 0.1, 0.5), spot(&h, 0.6, 0.5));
    drag(&mut h, from, to);
    let painted = notes(&h).len();
    assert!(painted > 1, "{painted}");

    press(&mut h, Key::T);
    let first = note_rects(&h)[0];
    click(&mut h, first.center(), PointerButton::Primary);
    assert_eq!(notes(&h).iter().filter(|n| n.muted).count(), 1);

    press(&mut h, Key::D);
    click(&mut h, first.center(), PointerButton::Primary);
    assert_eq!(notes(&h).len(), painted - 1);
}

#[test]
fn the_slice_tool_cuts_a_note_of_a_pattern_never_placed() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let note = note_rects(&h)[0];
    let edge = pos2(note.right() - 2.0, note.center().y);
    let across = note.width() * 3.0;
    drag(&mut h, edge, edge + vec2(across, 0.0));
    let long = note_rects(&h)[0];

    press(&mut h, Key::C);
    assert_eq!(tool(&h), Tool::Slice);
    let x = long.center().x;
    drag(&mut h, pos2(x, long.top() - 30.0), pos2(x, long.bottom() + 30.0));
    assert_eq!(notes(&h).len(), 2, "{long:?} {:?}", notes(&h));
}

#[test]
fn select_and_zoom_tools() {
    let mut h = roll();
    three(&mut h);
    press(&mut h, Key::E);
    let (from, to) = (spot(&h, 0.02, 0.2), spot(&h, 0.95, 0.9));
    drag(&mut h, from, to);
    assert_eq!(h.state().piano_roll().selected.len(), 3);

    press(&mut h, Key::Z);
    let width = h.state().piano_roll().beat_width;
    let (from, to) = (spot(&h, 0.1, 0.5), spot(&h, 0.3, 0.5));
    drag(&mut h, from, to);
    assert!(h.state().piano_roll().beat_width > width);
    assert_eq!(h.state().piano_roll().selected.len(), 3, "zooming picks nothing and drops nothing");
    assert_eq!(notes(&h).len(), 3, "zooming edits nothing");
}

#[test]
fn the_lane_chooser_shows_another_value() {
    let mut h = roll();
    h.get_by_label_contains("Lane: Velocity").click();
    h.run();
    h.get_by_label("Show Release lane").click();
    h.run();
    assert!(h.query_by_label_contains("Lane: Release").is_some());
}

#[test]
fn a_narrow_window_keeps_every_tool_in_a_menu() {
    let mut h = roll();
    // The window's right edge, pulled far in.
    let title = h.get_by_label("Piano Roll window").rect();
    let grid = grid(&h);
    let edge = pos2(title.right() - 1.0, grid.center().y);
    drag(&mut h, edge, pos2(title.left(), edge.y));
    let narrow = h.get_by_label("Piano Roll window").rect();
    assert!(narrow.width() < title.width(), "{narrow:?} {title:?}");
    assert!(h.query_by_label_contains("Lane: Velocity").is_some());
    assert!(h.query_by_label("Tools").is_some());
}

/// The tools are painted where they are: the editor's box hides what is painted after it outside
/// itself, and the title bar is outside it.
#[test]
fn the_tools_in_the_title_bar_are_not_clipped_away() {
    let mut h = roll();
    h.run();
    let title = h.get_by_label("Piano Roll window").rect();
    let painted = h.output().shapes.iter().filter(|shape| {
        let at = shape.shape.visual_bounding_rect();
        let seen = at.intersect(shape.clip_rect);
        // The tools: small shapes right of the heading and left of the window's own buttons.
        seen.is_positive() && at.width() < 24.0 && title.contains_rect(at) && at.center().x > title.center().x
    });
    assert!(painted.count() > 8, "the title bar's tools show");
}

#[test]
fn a_touchpads_small_turns_add_up_to_one_step() {
    let mut h = roll();
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    let before = notes(&h)[0].velocity;
    let at = note_rects(&h)[0].center();
    h.hover_at(at);
    h.event(Event::ModifiersChanged(Modifiers::ALT));
    h.run();
    // Four turns of 10 points are one notch.
    for _ in 0..4 {
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -10.0),
            modifiers: Modifiers::ALT,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        h.step();
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    // Velocity is held from 0 to 1; a step is 4 of its 127.
    assert_eq!(((before - notes(&h)[0].velocity) * 127.0).round(), 4.0);
}

#[test]
fn the_zoom_tools_right_click_deletes_nothing_whatever_the_preset() {
    let mut app = demo_app();
    let mut keymap = app.keymap().clone();
    keymap.set_preset(Preset::MouseFirst);
    app.set_keymap(keymap);
    let mut h = window_with_step(app, 1.0 / 60.0);
    for key in [Key::F6, Key::F4, Key::F7] {
        press(&mut h, key);
    }
    let at = spot(&h, 0.2, 0.5);
    click(&mut h, at, PointerButton::Primary);
    press(&mut h, Key::Z);
    let at = note_rects(&h)[0].center();
    click(&mut h, at, PointerButton::Secondary);
    assert_eq!(notes(&h).len(), 1);
}
