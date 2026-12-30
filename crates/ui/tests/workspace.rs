// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pattern workspace: its windows opened, raised, closed, moved and resized by the pointer and
//! the keys, kept inside the main area and kept between sessions.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use renandaw_ui::settings::Settings;
use renandaw_ui::settings::workspace_layout::{MIN_SIZE, WindowKind, WorkspaceLayout};
use renandaw_ui::{App, View};

use super::window::{demo_app, window_with_step};

type Window = Harness<'static, App>;

const KEYS: [(Key, WindowKind); 4] = [
    (Key::F5, WindowKind::Playlist),
    (Key::F6, WindowKind::ChannelRack),
    (Key::F7, WindowKind::PianoRoll),
    (Key::F9, WindowKind::Mixer),
];

/// The demo project in the Launcher, its workspace not shown yet.
fn demo() -> Window {
    window_with_step(demo_app(), 1.0 / 60.0)
}

/// The demo with `open` opened by their keys, in that order.
fn with(open: &[Key]) -> Window {
    let mut h = demo();
    for key in open {
        press(&mut h, *key);
    }
    h
}

fn press(h: &mut Window, key: Key) {
    h.key_press(key);
    h.run();
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn layout(h: &Window) -> WorkspaceLayout {
    h.state().settings().view.workspace
}

fn title(h: &Window, kind: WindowKind) -> Rect {
    h.get_by_label(&format!("{} window", kind.title())).rect()
}

fn shows(h: &Window, kind: WindowKind) -> bool {
    h.query_by_label(&format!("{} window", kind.title())).is_some()
}

/// Presses at `from`, moves to `to` and lets go.
fn drag(h: &mut Window, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for part in [0.5, 1.0] {
        h.hover_at(from + (to - from) * part);
        h.step();
    }
    h.drop_at(to);
    h.run();
}

/// The title bar where nothing covers it: past the title, before the buttons.
fn grip(h: &Window, kind: WindowKind) -> Pos2 {
    let bar = title(h, kind);
    bar.left_center() + vec2(bar.width() / 2.0, 0.0)
}

#[test]
fn a_windows_key_opens_it_raises_it_when_covered_and_closes_it_in_front() {
    let mut h = demo();
    for (key, kind) in KEYS {
        press(&mut h, key);
        assert!(shows(&h, kind), "{key:?} opens the {}", kind.title());
        assert_eq!(layout(&h).front(), Some(kind));
    }
    assert!(WindowKind::ALL.into_iter().all(|kind| shows(&h, kind)), "all four over each other");

    press(&mut h, Key::F6);
    assert_eq!(layout(&h).front(), Some(WindowKind::ChannelRack), "covered: it comes to the front");
    press(&mut h, Key::F6);
    assert!(!shows(&h, WindowKind::ChannelRack), "in front: it closes");
    assert_eq!(layout(&h).front(), Some(WindowKind::Mixer), "the one behind it is in front again");
}

#[test]
fn a_key_pressed_in_a_full_view_shows_the_workspace_and_the_views_come_back() {
    let mut h = demo();
    click(&mut h, "Arrangement view");
    press(&mut h, Key::F9);
    assert!(shows(&h, WindowKind::Mixer) && shows(&h, WindowKind::Playlist));
    press(&mut h, Key::Tab);
    assert!(!shows(&h, WindowKind::Mixer), "Tab goes back to the full view");
    assert_eq!(h.state().view(), View::Arrangement);
    // The Mixer was in front when the workspace went away: its key brings it back, never closed.
    press(&mut h, Key::F9);
    assert!(shows(&h, WindowKind::Mixer));
    click(&mut h, "Launcher view");
    assert!(!shows(&h, WindowKind::Mixer));
    assert_eq!(h.state().view(), View::Session);
}

#[test]
fn the_control_bars_buttons_open_and_close_the_windows() {
    let mut h = demo();
    for kind in WindowKind::ALL {
        let button = format!("{} view", kind.title());
        click(&mut h, &button);
        assert!(layout(&h).is_open(kind), "{button} opens it");
        assert_eq!(layout(&h).front(), Some(kind));
        click(&mut h, &button);
        assert!(!layout(&h).is_open(kind), "{button} closes it");
    }
}

#[test]
fn a_click_raises_a_window_and_its_close_button_closes_it() {
    let mut h = with(&[Key::F7, Key::F6]);
    let at = title(&h, WindowKind::PianoRoll).left_center() + vec2(15.0, 0.0);
    drag(&mut h, at, at);
    assert_eq!(layout(&h).front(), Some(WindowKind::PianoRoll));
    click(&mut h, "Close Piano Roll");
    assert!(!shows(&h, WindowKind::PianoRoll));
    assert_eq!(layout(&h).front(), Some(WindowKind::ChannelRack));
}

#[test]
fn a_press_on_the_playlist_behind_leaves_the_windows_over_it() {
    let mut h = with(&[Key::F5, Key::F6]);
    let at = title(&h, WindowKind::Playlist).left_center() + vec2(30.0, 0.0);
    drag(&mut h, at, at);
    assert!(shows(&h, WindowKind::ChannelRack), "the window filling the workspace stays behind");
    let rack = grip(&h, WindowKind::ChannelRack);
    let before = title(&h, WindowKind::ChannelRack);
    drag(&mut h, rack, rack + vec2(40.0, 30.0));
    assert_ne!(title(&h, WindowKind::ChannelRack), before, "and it is still the one the pointer takes");
}

#[test]
fn a_title_bar_moves_its_window_and_never_out_of_the_workspace() {
    let mut h = with(&[Key::F6]);
    let area = title(&h, WindowKind::Playlist);
    let before = title(&h, WindowKind::ChannelRack);
    let from = grip(&h, WindowKind::ChannelRack);
    drag(&mut h, from, from + vec2(40.0, 40.0));
    let moved = title(&h, WindowKind::ChannelRack);
    assert!((moved.min - before.min - vec2(40.0, 40.0)).length() < 1.5, "{before:?} to {moved:?}");
    assert!((moved.width() - before.width()).abs() < 1.5);

    let from = grip(&h, WindowKind::ChannelRack);
    drag(&mut h, from, Pos2::new(-500.0, -500.0));
    let held = title(&h, WindowKind::ChannelRack);
    assert!(held.left() >= area.left() - 0.5 && held.top() >= area.top() - 0.5, "{held:?} in {area:?}");
}

#[test]
fn the_corner_resizes_a_window_down_to_its_least_size() {
    let mut h = with(&[Key::F6]);
    let size = |h: &Window| {
        let corner = h.get_by_label("Resize Channel Rack").rect();
        corner.max - title(h, WindowKind::ChannelRack).min
    };
    let before = size(&h);
    let at = h.get_by_label("Resize Channel Rack").rect().center();
    drag(&mut h, at, at + vec2(40.0, 50.0));
    let grown = size(&h);
    assert!((grown - before - vec2(40.0, 50.0)).length() < 2.0, "{before:?} to {grown:?}");

    let at = h.get_by_label("Resize Channel Rack").rect().center();
    drag(&mut h, at, at - vec2(2000.0, 2000.0));
    assert!((size(&h) - MIN_SIZE).length() < 4.0, "{:?}", size(&h));
}

#[test]
fn a_window_stays_whole_in_a_smaller_main_window_and_gets_its_place_back() {
    let mut h = with(&[Key::F6]);
    let from = grip(&h, WindowKind::ChannelRack);
    drag(&mut h, from, from + vec2(5000.0, 5000.0));
    let before = title(&h, WindowKind::ChannelRack);
    let whole = h.ctx.content_rect().size();

    h.set_size(vec2(900.0, 500.0));
    h.run();
    let small = title(&h, WindowKind::ChannelRack);
    let corner = h.get_by_label("Resize Channel Rack").rect().max;
    let screen = h.ctx.content_rect();
    assert!(screen.contains(small.min) && screen.contains(corner - vec2(0.5, 0.5)), "{small:?} {corner:?}");

    h.set_size(whole);
    h.run();
    assert!((title(&h, WindowKind::ChannelRack).min - before.min).length() < 1.5);
}

#[test]
fn a_double_click_on_the_title_bar_fills_the_workspace_and_gives_the_place_back() {
    let mut h = with(&[Key::F6]);
    let before = title(&h, WindowKind::ChannelRack);
    let twice = |h: &mut Window| {
        let at = grip(h, WindowKind::ChannelRack);
        h.hover_at(at);
        for pressed in [true, false, true, false] {
            let modifiers = Modifiers::NONE;
            h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers });
        }
        h.run();
    };
    twice(&mut h);
    assert!(layout(&h).window(WindowKind::ChannelRack).unwrap().filled);
    assert!(title(&h, WindowKind::ChannelRack).width() > before.width());
    click(&mut h, "Restore Channel Rack");
    assert!((title(&h, WindowKind::ChannelRack).min - before.min).length() < 1.5);
}

#[test]
fn ctrl_shift_h_puts_the_windows_back() {
    let mut h = with(&[Key::F6, Key::F9]);
    let from = grip(&h, WindowKind::Mixer);
    drag(&mut h, from, from + vec2(-70.0, -60.0));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::H);
    h.run();
    let mut first = WorkspaceLayout::default();
    first.shown = true;
    assert_eq!(layout(&h), first);
    assert!(shows(&h, WindowKind::Playlist) && !shows(&h, WindowKind::Mixer));
}

#[test]
fn the_windows_come_back_where_they_were_from_the_settings_file() {
    let mut h = with(&[Key::F6, Key::F7]);
    let from = grip(&h, WindowKind::PianoRoll);
    drag(&mut h, from, from + vec2(33.0, 27.0));
    let (kept, at) = (layout(&h), title(&h, WindowKind::PianoRoll));

    let settings = Settings::from_text(&h.state().settings().to_text()).0;
    let mut app = demo_app();
    let browser = app.settings().browser_open;
    app.set_settings(&egui::Context::default(), Settings { browser_open: browser, ..settings });
    let again = window_with_step(app, 1.0 / 60.0);
    assert_eq!(layout(&again), kept);
    assert_eq!(title(&again, WindowKind::PianoRoll), at);
    assert!(shows(&again, WindowKind::ChannelRack));
}

#[test]
fn a_malformed_workspace_in_the_settings_file_is_the_first_one() {
    for line in ["", "shown", "shown playlist:open:filled:-", "shown playlist:open:filled:1,2,3,99999999999"] {
        let settings = Settings::from_text(&format!("workspace = {line}\n")).0;
        assert_eq!(settings.view.workspace, WorkspaceLayout::default(), "{line:?}");
    }
}

#[test]
fn a_new_project_opens_with_the_playlist_filling_the_workspace() {
    let mut h = with(&[Key::F6, Key::F9]);
    h.state_mut().open_project_dialog(false);
    h.run();
    h.get_by_label("New blank project").click();
    h.run();
    assert!(h.state_mut().take_new_request().is_some());
    h.run();
    let layout = layout(&h);
    assert!(layout.shown && layout.window(WindowKind::Playlist).unwrap().filled);
    assert!(shows(&h, WindowKind::Playlist));
    assert!(!shows(&h, WindowKind::ChannelRack) && !shows(&h, WindowKind::Mixer));
}

#[test]
fn a_block_opened_in_the_playlist_shows_its_notes_in_the_piano_roll_window() {
    let mut h = with(&[Key::F5]);
    click(&mut h, "New pattern");
    let rows = h.get_by_label("Playlist rows").rect();
    let at = rows.min + vec2(104.0 + 24.0, 24.0 + 22.0);
    // One places it, then a double click.
    for _ in 0..3 {
        h.hover_at(at);
        h.run();
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers });
            h.step();
        }
        h.run();
    }
    assert!(shows(&h, WindowKind::PianoRoll));
    assert_eq!(layout(&h).front(), Some(WindowKind::PianoRoll));
    assert!(shows(&h, WindowKind::Playlist), "over the Playlist");
}

/// A window hides what is behind it: its whole box is painted, in a solid color, before its contents.
#[test]
fn a_window_is_painted_solid() {
    let mut h = with(&[Key::F5, Key::F7]);
    let bar = title(&h, WindowKind::PianoRoll);
    let solid = |h: &Window| {
        h.output().shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => {
                shape.fill.a() == 255
                    && shape.rect.height() > MIN_SIZE.y - 1.0
                    && (shape.rect.left() - bar.left()).abs() < 4.0
                    && (shape.rect.width() - bar.width()).abs() < 8.0
            }
            _ => false,
        })
    };
    assert!(solid(&h));
    h.run_steps(3);
    assert!(solid(&h));
}

/// The boxes painted in the windows' own color, from the back.
fn painted(h: &Window) -> Vec<Rect> {
    let sides: Vec<f32> = WindowKind::ALL.iter().filter(|kind| shows(h, **kind)).map(|k| title(h, *k).left()).collect();
    let mut boxes: Vec<Rect> = Vec::new();
    for clipped in &h.output().shapes {
        if let egui::Shape::Rect(shape) = &clipped.shape
            && shape.fill.a() == 255
            && shape.rect.height() > MIN_SIZE.y - 1.0
            && shape.rect.top() > 60.0
            && sides.iter().any(|left| (shape.rect.left() - left).abs() < 4.0)
            && boxes.last() != Some(&shape.rect)
        {
            boxes.push(shape.rect);
        }
    }
    boxes
}

/// egui keeps the order of its layers between runs: one that does not match the windows' own is
/// not followed, and the window that fills the workspace never covers the others.
#[test]
fn windows_are_stacked_as_they_were_opened_whatever_order_egui_kept() {
    let mut h = with(&[Key::F5, Key::F6, Key::F7]);
    let right = painted(&h);
    assert_eq!(right.len(), 3, "{right:?}");
    let kept: Vec<egui::LayerId> =
        h.ctx.memory(|memory| memory.layer_ids().filter(|l| l.order == egui::Order::Background).collect());
    h.ctx.memory_mut(|memory| memory.reset_areas());
    for layer in kept.into_iter().rev() {
        h.ctx.move_to_top(layer);
    }
    h.run_steps(3);
    h.run();
    assert_eq!(painted(&h), right);
}
