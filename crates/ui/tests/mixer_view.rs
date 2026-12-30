// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Mixer view: the strips at full height and the selected track's effects beside them, each
//! switched, moved and removed there; the Launcher keeps its own mixer height.

#![allow(clippy::unwrap_used)] // test helpers outside #[test] functions

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use renandaw_engine::model::{Device, DeviceKind};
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
    // The name row shows in tall strips only; the strip itself always does.
    let at = harness.get_by_label("Drums channel strip").rect().center_top() + egui::vec2(0.0, 12.0);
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
    click(&mut harness, "Move 1 Utility down");
    assert_eq!(effects(&harness), chain(&[("Limiter", true), ("Utility", false)]));
    click(&mut harness, "Move 2 Utility up");
    assert_eq!(effects(&harness), chain(&[("Utility", false), ("Limiter", true)]));
    click(&mut harness, "Remove 1 Utility");
    assert_eq!(effects(&harness), chain(&[("Limiter", true)]));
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
