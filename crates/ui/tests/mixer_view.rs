// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Mixer view: the strips at full height and the selected track's effects beside them, each
//! switched, moved and removed there; the Launcher keeps its own mixer height.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use renandaw_engine::model::{ChannelRole, Device, DeviceKind};
use renandaw_session::Session;
use renandaw_ui::demo::demo_project;
use renandaw_ui::settings::Settings;
use renandaw_ui::{App, View, kit::theme};

/// The demo project with two effects on Drums, in the Mixer view, Drums selected.
fn mixer(size: (f32, f32)) -> Harness<'static, App> {
    let mut project = demo_project();
    for name in ["Utility", "Limiter"] {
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
    // The switch becomes the send's knob.
    assert!(harness.query_by_label(&format!("Send Drums to {target}")).is_none());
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
