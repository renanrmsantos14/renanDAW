// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Mixer view: the strips at full height and the selected track's effects beside them, each
//! switched, moved and removed there; the Launcher keeps its own mixer height.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use renandaw_engine::model::{ChannelRole, CrossfadeAssign, Device, DeviceKind};
use renandaw_session::Session;
use renandaw_ui::demo::demo_project;
use renandaw_ui::settings::Settings;
use renandaw_ui::{App, View, kit::theme};

/// The demo project with two effects on Drums, in the Mixer view, Drums selected.
fn mixer(size: (f32, f32)) -> Harness<'static, App> {
    mixer_with(size, &["Utility", "Limiter"])
}

fn mixer_with(size: (f32, f32), names: &[&str]) -> Harness<'static, App> {
    let mut project = demo_project();
    for &name in names {
        let kind = DeviceKind::Builtin(name.to_lowercase());
        project.channels[0].devices.push(Device::new(name, kind));
    }
    let mut app = App::new();
    app.set_session(Session::new(project), &[]);
    let mut harness = Harness::builder()
        .allow_missing_glyphs()
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(60)
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    theme::install(&harness.ctx);
    let ctx = harness.ctx.clone();
    harness.state_mut().set_settings(&ctx, Settings::default());
    harness.state_mut().set_browser_open(false);
    harness.run();
    harness.get_by_label("Mixer view").click();
    harness.run();
    select_drums(&mut harness);
    harness
}

fn select_drums(harness: &mut Harness<'static, App>) {
    select(harness, "Drums channel strip");
}

/// A click near the strip's top, clear of its fader.
fn select(harness: &mut Harness<'static, App>, strip: &str) {
    let at = harness.get_by_label(strip).rect().center_top() + egui::vec2(0.0, 12.0);
    harness.hover_at(at);
    harness.run();
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

fn effects(harness: &Harness<'static, App>) -> Vec<(String, bool)> {
    let project = harness.state().session().unwrap().project();
    project.channels[0].devices.iter().map(|d| (d.name.clone(), d.enabled)).collect()
}

fn click(harness: &mut Harness<'static, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run();
}

/// Right-click `on`, then the menu's `entry`.
fn menu(harness: &mut Harness<'static, App>, on: &str, entry: &str) {
    harness.get_by_label(on).click_secondary();
    harness.run();
    click(harness, entry);
}

fn chain(shown: &[(&str, bool)]) -> Vec<(String, bool)> {
    shown.iter().map(|(name, on)| (name.to_string(), *on)).collect()
}

#[test]
fn the_effects_beside_the_strips_switch_move_and_go() {
    let mut harness = mixer((1280.0, 900.0));
    assert!(harness.query_by_label("Add effect").is_some());
    assert_eq!(effects(&harness), chain(&[("Utility", true), ("Limiter", true)]));
    click(&mut harness, "Turn 1 Utility off");
    assert_eq!(effects(&harness), chain(&[("Utility", false), ("Limiter", true)]));
    menu(&mut harness, "Open 1 Utility", "Move down");
    assert_eq!(effects(&harness), chain(&[("Limiter", true), ("Utility", false)]));
    menu(&mut harness, "Open 2 Utility", "Move up");
    assert_eq!(effects(&harness), chain(&[("Utility", false), ("Limiter", true)]));
    menu(&mut harness, "Open 1 Utility", "Remove");
    assert_eq!(effects(&harness), chain(&[("Limiter", true)]));
}

/// Press at the middle of `from`, move to `to` and release, a frame each.
fn drag(harness: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.run();
}

fn undo(harness: &mut Harness<'static, App>) {
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
}

#[test]
fn a_drag_reorders_the_effects_as_one_undo() {
    let mut harness = mixer((1280.0, 900.0));
    let from = harness.get_by_label("Open 1 Utility").rect().center();
    let below = harness.get_by_label("Open 2 Limiter").rect().center_bottom() - egui::vec2(0.0, 4.0);
    drag(&mut harness, from, below);
    assert_eq!(effects(&harness), chain(&[("Limiter", true), ("Utility", true)]));
    undo(&mut harness);
    assert_eq!(effects(&harness), chain(&[("Utility", true), ("Limiter", true)]));
}

#[test]
fn the_cross_on_an_effect_removes_it() {
    let mut harness = mixer((1280.0, 900.0));
    click(&mut harness, "Remove 1 Utility");
    assert_eq!(effects(&harness), chain(&[("Limiter", true)]));
    undo(&mut harness);
    assert_eq!(effects(&harness), chain(&[("Utility", true), ("Limiter", true)]));
}

#[test]
fn a_low_window_offers_cue_and_crossfader_in_the_strips_menu() {
    let mut harness = mixer((1280.0, 900.0));
    // With room, the strip has the buttons and the menu has no more than the track's own.
    assert!(harness.query_by_label("Cue Drums on the headphones").is_some());
    harness.get_by_label("Track Drums").click_secondary();
    harness.run();
    assert!(harness.query_by_label_contains("Assign track name to clips").is_some(), "the track's menu is open");
    assert!(harness.query_by_label("Crossfader A").is_none());
    let mut harness = mixer((640.0, 360.0));
    click(&mut harness, "Maximize Mixer");
    assert!(harness.query_by_label("Cue Drums on the headphones").is_none());
    let drums = |h: &Harness<'static, App>| h.state().session().unwrap().project().channels[0].clone();
    menu(&mut harness, "Track Drums", "Cue on the headphones");
    assert!(drums(&harness).cue);
    menu(&mut harness, "Track Drums", "Crossfader B");
    let project = harness.state().session().unwrap().project();
    let assign = project.tracks.first().map(|t| t.crossfade_assign);
    assert_eq!(assign, Some(CrossfadeAssign::B));
}

#[test]
fn main_is_first_and_right_click_on_mute_solos_one_track() {
    let mut harness = mixer((1280.0, 900.0));
    let main = harness.get_by_label("Select Main").rect();
    assert!(main.right() < harness.get_by_label("Drums channel strip").rect().left());
    assert!((main.height() - harness.get_by_label("Drums channel strip").rect().height()).abs() < 1.0);
    harness.get_by_label("Turn Bass off").click_secondary();
    harness.run();
    let project = harness.state().session().unwrap().project();
    let solo: Vec<(&str, bool)> = project.channels.iter().map(|c| (c.name.as_str(), c.solo)).collect();
    assert!(solo.iter().all(|(name, on)| *on == (*name == "Bass")), "{solo:?}");
    click(&mut harness, "Turn Bass off");
    assert!(harness.state().session().unwrap().project().channels.iter().any(|c| c.name == "Bass" && c.mute));
}

#[test]
fn the_send_switch_routes_and_sends_from_the_selected_strip() {
    let mut harness = mixer((1280.0, 900.0));
    let project = harness.state().session().unwrap().project();
    let target = project.channels.iter().rfind(|c| c.role == ChannelRole::Effect).unwrap().name.clone();
    let level = |h: &Harness<'static, App>| {
        let project = h.state().session().unwrap().project();
        let to = project.channels.iter().rfind(|c| c.role == ChannelRole::Effect).unwrap().id;
        project.channels[0].sends.iter().any(|s| s.target == to && s.level > 0.0)
    };
    assert!(!level(&harness));
    click(&mut harness, &format!("Send Drums to {target}"));
    assert!(level(&harness));
    // The switch becomes the send's knob, with a lit switch beside it that takes the send away.
    assert!(harness.query_by_label(&format!("Send Drums to {target}")).is_none());
    click(&mut harness, &format!("Stop sending Drums to {target}"));
    assert!(!level(&harness));
    assert!(harness.query_by_label(&format!("Send Drums to {target}")).is_some());
    undo(&mut harness);
    assert!(level(&harness));
}

#[test]
fn an_effect_with_dry_wet_has_a_knob_and_an_empty_strip_offers_to_add_one() {
    let mut harness = mixer((1280.0, 900.0));
    assert!(harness.query_by_label("1 Utility mix").is_none());
    select(&mut harness, "Select Main");
    assert!(harness.query_by_value("Nothing on this track yet.").is_some());
    // The search keeps asking for repaints: a fixed number of frames.
    harness.get_by_label("Add effect").click();
    harness.run_steps(8);
    harness.event(egui::Event::Text("compressor".into()));
    harness.run_steps(8);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(8);
    let main = |h: &Harness<'static, App>| {
        let project = h.state().session().unwrap().project();
        project.channels.iter().find(|c| c.role == ChannelRole::Master).unwrap().devices.clone()
    };
    assert_eq!(main(&harness).len(), 1);
    let at = harness.get_by_label("1 Compressor mix").rect().center();
    harness.hover_at(at);
    harness.step();
    harness.drag_at(at);
    harness.step();
    harness.hover_at(at + egui::vec2(0.0, 60.0));
    harness.step();
    harness.drop_at(at + egui::vec2(0.0, 60.0));
    harness.run_steps(8);
    let mix = |h: &Harness<'static, App>| main(h)[0].params.iter().find(|p| p.id == "mix").map(|p| p.value);
    assert!(mix(&harness).is_some_and(|v| v < 1.0), "{:?}", mix(&harness));
    // One drag, one undo: the dry/wet is back and the effect stays.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(8);
    assert!(mix(&harness).is_none_or(|v| v >= 1.0), "{:?}", mix(&harness));
    assert_eq!(main(&harness).len(), 1);
}

#[test]
fn the_mixer_window_stays_a_mixer_when_another_project_loads() {
    let mut harness = mixer((1280.0, 900.0));
    harness.state_mut().set_session(Session::new(demo_project()), &[]);
    harness.run();
    assert!(harness.query_by_label("Select Main").is_some());
    assert!(harness.query_by_label("Stop all clips").is_none());
}

#[test]
fn the_launcher_comes_back_as_it_was() {
    let mut harness = mixer((1280.0, 900.0));
    let height = harness.state().settings().view.mixer_height;
    click(&mut harness, "Show the mixer's I/O");
    click(&mut harness, "Hide the mixer's I/O");
    click(&mut harness, "Launcher view");
    assert!(harness.state().view() == View::Session && harness.query_by_label("Add effect").is_none());
    assert_eq!(harness.state().settings().view.mixer_height, height);
}

#[test]
fn a_small_window_still_shows_the_strips_and_the_effects() {
    let mut harness = mixer((640.0, 400.0));
    click(&mut harness, "Maximize Mixer");
    select_drums(&mut harness);
    assert!(harness.query_by_label("Turn 1 Utility off").is_some());
}

#[test]
fn a_double_click_puts_the_pan_back() {
    let mut harness = mixer((1280.0, 900.0));
    let at = harness.get_by_label("Drums pan").rect().center();
    let pan = |h: &Harness<'static, App>| h.state().session().unwrap().project().channels[0].pan;
    drag(&mut harness, at, at - egui::vec2(0.0, 40.0));
    assert!(pan(&harness) > 0.0, "{}", pan(&harness));
    // Frames between, so the drag never counts toward the double-click.
    harness.run_steps(40);
    harness.get_by_label("Drums pan").click();
    harness.get_by_label("Drums pan").click();
    harness.run();
    assert!(pan(&harness).abs() < 1e-9, "{}", pan(&harness));
}

#[test]
fn a_double_click_puts_the_dry_wet_back_to_the_effects_default() {
    let mut harness = mixer_with((1280.0, 900.0), &["Reverb"]);
    let at = harness.get_by_label("1 Reverb mix").rect().center();
    let mix = |h: &Harness<'static, App>| {
        let project = h.state().session().unwrap().project();
        project.channels[0].devices[0].params.iter().find(|p| p.id == "mix").map(|p| p.value)
    };
    drag(&mut harness, at, at - egui::vec2(0.0, 30.0));
    let raised = mix(&harness);
    assert!(raised.is_some_and(|v| v > 0.6), "{raised:?}");
    // Frames between, so the drag never counts toward the double-click.
    harness.run_steps(40);
    harness.get_by_label("1 Reverb mix").click();
    harness.get_by_label("1 Reverb mix").click();
    harness.run();
    assert!(mix(&harness).is_some_and(|v| (v - 0.55).abs() < 1e-9), "{:?}", mix(&harness));
}

#[test]
fn a_low_window_keeps_the_fader_with_the_io_open() {
    let mut harness = mixer((1440.0, 450.0));
    click(&mut harness, "Maximize Mixer");
    // An audio track: its input block would take the room the fader has left.
    click(&mut harness, "+ Audio track");
    click(&mut harness, "Show the mixer's I/O");
    assert!(harness.query_by_label("Drums volume").is_some());
}

fn drums_mix(harness: &Harness<'static, App>) -> Option<f64> {
    let project = harness.state().session().unwrap().project();
    project.channels[0].devices[0].params.iter().find(|p| p.id == "mix").map(|p| p.value)
}

#[test]
fn a_number_typed_on_the_dry_wet_knob_is_a_percent() {
    let mut harness = mixer_with((1280.0, 900.0), &["Reverb"]);
    click(&mut harness, "1 Reverb mix");
    harness.event(egui::Event::Text("20".into()));
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(drums_mix(&harness).is_some_and(|v| (v - 0.2).abs() < 1e-9), "{:?}", drums_mix(&harness));
}

#[test]
fn a_strip_scrolled_under_main_takes_no_clicks_there() {
    let mut harness = mixer((640.0, 600.0));
    click(&mut harness, "Maximize Mixer");
    // The window eases to its new size.
    harness.run_steps(40);
    let main = harness.get_by_label("Select Main").rect();
    let strip = harness.get_by_label("Drums channel strip").rect();
    let mute = harness.get_by_label("Turn Drums off").rect();
    let scroll = 60.0;
    wheel(&mut harness, strip.center(), -scroll);
    let moved = harness.get_by_label("Drums channel strip").rect();
    assert!(moved.right() < strip.right(), "{moved:?} {strip:?}");
    // Where the hidden half of the mute button would be: Main's card.
    let at = egui::pos2(main.right() - 8.0, mute.center().y);
    harness.hover_at(at);
    harness.run();
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
    assert!(!harness.state().session().unwrap().project().channels[0].mute);
}

#[test]
fn a_group_offers_no_route_that_would_make_a_loop() {
    let mut harness = mixer((1280.0, 900.0));
    let group = |h: &mut Harness<'static, App>, track: &str, name: &str| {
        h.state_mut().run(&renandaw_ui::kit::widgets::Action::new(
            "track.group",
            serde_json::json!({ "tracks": [track], "name": name }),
        ));
        h.run();
    };
    group(&mut harness, "Drums", "Outer");
    group(&mut harness, "Drums", "Inner");
    select(&mut harness, "Outer channel strip");
    assert!(harness.query_by_label("Route Outer to Inner").is_none());
    assert!(harness.query_by_label("Route Outer to Main").is_some());
    select(&mut harness, "Inner channel strip");
    assert!(harness.query_by_label("Route Inner to Outer").is_some());
    // The output list of the I/O section leaves it out too.
    click(&mut harness, "Show the mixer's I/O");
    click(&mut harness, "Outer strip output: Main");
    assert!(harness.query_by_label("Inner").is_none());
}

#[test]
fn a_very_short_window_draws_no_control_over_the_track_name() {
    let mut harness = mixer((640.0, 312.0));
    click(&mut harness, "Maximize Mixer");
    harness.run_steps(40);
    let name = harness.get_by_label("Track Drums").rect();
    assert!(harness.query_by_label("Drums pan").is_none());
    let mute = harness.get_by_label("Turn Drums off").rect();
    assert!(mute.top() > name.bottom() + 20.0, "name {name:?}, mute {mute:?}");
}

fn wheel(harness: &mut Harness<'static, App>, over: egui::Pos2, by: f32) {
    harness.hover_at(over);
    harness.run();
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, by),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run();
}

#[test]
fn the_wheel_over_a_send_that_is_on_scrolls_the_strips() {
    let mut harness = mixer((640.0, 600.0));
    click(&mut harness, "Maximize Mixer");
    harness.run_steps(40);
    let project = harness.state().session().unwrap().project();
    let target = project.channels.iter().rfind(|c| c.role == ChannelRole::Effect).unwrap().name.clone();
    let strip = harness.get_by_label("Drums channel strip").rect().center();
    wheel(&mut harness, strip, -2000.0);
    click(&mut harness, &format!("Send Drums to {target}"));
    let knob = format!("Drums send to {target}");
    let before = harness.get_by_label(&knob).rect().center();
    wheel(&mut harness, before, 40.0);
    let after = harness.get_by_label(&knob).rect().center();
    assert!(after.x > before.x + 20.0, "{before:?} {after:?}");
}
