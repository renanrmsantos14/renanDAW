// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn area(width: f32, height: f32) -> Rect {
    Rect::from_min_size(Pos2::new(10.0, 40.0), Vec2::new(width, height))
}

fn rect(layout: &WorkspaceLayout, kind: WindowKind, area: Rect) -> Rect {
    layout.window(kind).unwrap().rect(area)
}

#[test]
fn at_first_the_playlist_fills_the_workspace_and_the_others_are_closed() {
    let layout = WorkspaceLayout::default();
    assert!(!layout.shown);
    assert_eq!(layout.seen().iter().map(|w| w.kind).collect::<Vec<_>>(), [WindowKind::Playlist]);
    assert_eq!(rect(&layout, WindowKind::Playlist, area(1000.0, 700.0)), area(1000.0, 700.0));
}

#[test]
fn a_window_opened_is_in_front_and_one_that_fills_hides_those_behind() {
    let mut layout = WorkspaceLayout::default();
    layout.open(WindowKind::ChannelRack);
    layout.open(WindowKind::Mixer);
    assert_eq!(layout.front(), Some(WindowKind::Mixer));
    layout.open(WindowKind::ChannelRack);
    let seen: Vec<_> = layout.seen().iter().map(|w| w.kind).collect();
    assert_eq!(seen, [WindowKind::Playlist, WindowKind::Mixer, WindowKind::ChannelRack]);
    layout.open(WindowKind::Playlist);
    assert_eq!(layout.seen().iter().map(|w| w.kind).collect::<Vec<_>>(), [WindowKind::Playlist]);
    layout.close(WindowKind::Playlist);
    assert_eq!(layout.front(), Some(WindowKind::ChannelRack));
}

#[test]
fn a_smaller_workspace_moves_and_shrinks_a_window_and_a_larger_one_gives_it_back() {
    let mut layout = WorkspaceLayout::default();
    let large = area(1400.0, 800.0);
    let placed = Rect::from_min_size(large.min + Vec2::new(700.0, 300.0), Vec2::new(600.0, 400.0));
    layout.put(WindowKind::PianoRoll, placed, large);
    for (width, height) in [(900.0, 500.0), (500.0, 250.0), (300.0, 100.0), (0.0, 0.0)] {
        let small = area(width, height);
        assert!(small.contains_rect(rect(&layout, WindowKind::PianoRoll, small)), "{width} x {height}");
    }
    assert_eq!(rect(&layout, WindowKind::PianoRoll, area(900.0, 500.0)).size(), Vec2::new(600.0, 400.0));
    assert_eq!(rect(&layout, WindowKind::PianoRoll, large), placed);
}

#[test]
fn the_layout_reads_back_as_it_was_written() {
    let mut layout = WorkspaceLayout { shown: true, ..WorkspaceLayout::default() };
    let area = area(1400.0, 800.0);
    layout.open(WindowKind::Mixer);
    layout.put(WindowKind::Mixer, Rect::from_min_size(Pos2::new(200.0, 300.0), Vec2::new(800.0, 300.0)), area);
    layout.open(WindowKind::ChannelRack);
    layout.fill(WindowKind::Playlist, false);
    assert_eq!(WorkspaceLayout::parse(&layout.to_text()), Some(layout));
    assert_eq!(WorkspaceLayout::parse(&WorkspaceLayout::default().to_text()), Some(WorkspaceLayout::default()));
}

#[test]
fn a_text_that_is_not_a_whole_layout_is_none() {
    let good = WorkspaceLayout::default().to_text();
    for bad in [
        String::new(),
        "shown".into(),
        good.replace("hidden", "maybe"),
        good.replace("mixer", "playlist"),
        good.replace("mixer", "desk"),
        good.replacen(":-", ":1,2,3", 1),
        good.replacen(":-", ":1,2,3,4,5", 1),
        good.replacen(":-", ":1,2,-3,4", 1),
        good.replacen(":-", ":1,2,99999999999999999999,4", 1),
        good.replacen(":-", ":1,2,2147483647,4", 1),
        good.replacen(":-", ":NaN,2,3,4", 1),
        good.replacen(":-", ":-:-", 1),
        format!("{good} mixer:open:floating:-"),
        good.replace(":open", ""),
    ] {
        assert_eq!(WorkspaceLayout::parse(&bad), None, "{bad}");
    }
}

#[test]
fn a_dragged_edge_goes_to_the_line_it_is_near() {
    let others = [Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 600.0))];
    let window = Rect::from_min_max(Pos2::new(8.0, 100.0), Pos2::new(508.0, 400.0));
    let moved = snap(window, [true; 4], &others, 12.0);
    assert_eq!(moved, Rect::from_min_max(Pos2::new(0.0, 100.0), Pos2::new(500.0, 400.0)));
    let sized = snap(window, [true, false, false, false], &others, 12.0);
    assert_eq!(sized, Rect::from_min_max(Pos2::new(0.0, 100.0), Pos2::new(508.0, 400.0)));
    assert_eq!(snap(window, [false, false, true, true], &others, 12.0), window);
}
