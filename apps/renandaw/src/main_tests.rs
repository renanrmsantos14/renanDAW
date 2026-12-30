// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

struct ExclusiveTestOutput(std::sync::Arc<std::sync::atomic::AtomicBool>);

struct TestOutputOwner(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for TestOutputOwner {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::Release);
    }
}

impl renandaw_session::OutputHandle for TestOutputOwner {
    fn close(self: Box<Self>) -> Option<(u32, renandaw_engine::Plugins)> {
        None
    }
}

impl renandaw_session::AudioSystem for ExclusiveTestOutput {
    fn hosts(&self) -> Vec<renandaw_session::audio::HostInfo> {
        Vec::new()
    }

    fn open(
        &self,
        project: &renandaw_engine::model::Project,
        _audio: &renandaw_engine::AudioPool,
        _assets: &renandaw_engine::DeviceAssets,
        _choice: &OutputChoice,
        previous: Option<renandaw_session::Player>,
    ) -> Result<renandaw_session::audio::Opened, String> {
        drop(previous);
        self.0
            .compare_exchange(false, true, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire)
            .map_err(|_| "previous output is still open".to_string())?;
        let owner = TestOutputOwner(std::sync::Arc::clone(&self.0));
        let mut renderer = renandaw_engine::Renderer::new(project, 48_000, renandaw_session::devices())
            .map_err(|error| error.to_string())?;
        Ok(renandaw_session::audio::Opened {
            player: renandaw_session::Player::new(renderer.controller(), Some(Box::new(owner))),
            notice: None,
            plugins_kept: false,
        })
    }
}

#[test]
fn desktop_new_and_replace_release_the_old_output_before_opening_the_new_one() {
    let mut app = App::new();
    app.projects_mut().set_audio_system(std::sync::Arc::new(ExclusiveTestOutput(Default::default())));
    for how in [OpenAs::NewTab, OpenAs::NewTab, OpenAs::Replace] {
        assert!(open_project_with_audio(&mut app, Session::new(Default::default()), Vec::new(), how));
        let id = app.projects().active().unwrap();
        assert!(app.projects().get(id).unwrap().player().is_some());
        assert!(matches!(app.status(), Status::Done(_)));
    }
    assert_eq!(app.projects().len(), 2);
    assert_eq!(app.projects().outputs_opened(), 3);
}

#[test]
fn desktop_output_failure_keeps_the_new_project_and_reports_the_error() {
    let mut app = App::new();
    let busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    app.projects_mut().set_audio_system(std::sync::Arc::new(ExclusiveTestOutput(busy)));
    let mut project = renandaw_engine::model::Project::default();
    project.transport.tempo_bpm = 137.0;
    assert!(open_project_with_audio(&mut app, Session::new(project), Vec::new(), OpenAs::NewTab));
    let id = app.projects().active().unwrap();
    let kept = app.projects().get(id).unwrap();
    assert_eq!(kept.project().transport.tempo_bpm, 137.0);
    assert!(kept.player().is_none());
    assert!(matches!(app.status(), Status::Error(error) if error.contains("previous output is still open")));
}

/// The end of the process is called for once its limit has passed (#823).
#[test]
fn quitting_ends_the_process_after_its_limit() {
    let (ended, end) = std::sync::mpsc::channel();
    super::end_by(std::time::Duration::ZERO, move || {
        let _ = ended.send(());
    });
    assert!(end.recv().is_ok(), "the end was called");
}

use super::*;

fn parse(v: &[&str]) -> Result<Option<Args>, String> {
    parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_app_starts_in_the_workspace_until_another_view_is_chosen() {
    let started = |text: &str| {
        let mut settings = Settings::from_text(text).0;
        first_choices(&mut settings, text);
        settings
    };
    assert!(started("").view.workspace.shown);
    assert!(started("theme = night\n").view.workspace.shown);
    let mut left = started("");
    left.view.workspace.shown = false;
    assert!(!started(&left.to_text()).view.workspace.shown);
}

#[test]
fn settings_are_written_whole_over_the_old_file() {
    let dir = std::env::temp_dir().join(format!("renandaw-write-whole-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.txt");
    std::fs::write(&path, "old").unwrap();
    write_whole(&path, "animations = off\n").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "animations = off\n");
    assert!(!dir.join("settings.txt.tmp").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_project_or_none() {
    assert_eq!(parse(&[]).ok().flatten().map(|a| a.source), Some(Source::Nothing));
    assert_eq!(parse(&["--demo"]).ok().flatten().map(|a| a.source), Some(Source::Demo));
    assert_eq!(parse(&["set.als"]).ok().flatten().map(|a| a.source), Some(Source::Als("set.als".into())));
    assert!(matches!(parse(&["--help"]), Ok(None)));
    assert!(parse(&["--bogus"]).is_err());
    assert!(parse(&["a.als", "b.als"]).is_err());
    // The process serial number older macOS versions give an app Finder starts is no project.
    let psn = parse(&["-psn_0_12345", "Song.renandaw"]).ok().flatten().map(|a| a.source);
    assert_eq!(psn, Some(Source::Als("Song.renandaw".into())));
}

#[test]
fn renderer_and_animations_can_be_chosen() {
    let args = parse(&["--demo", "--renderer", "glow", "--no-animations"]).ok().flatten();
    assert_eq!(args.as_ref().map(|a| a.renderer), Some(Some(eframe::Renderer::Glow)));
    assert_eq!(args.map(|a| a.animations), Some(false));
    assert!(parse(&["--renderer", "metal"]).is_err());
    assert!(parse(&["--renderer"]).is_err());
}

#[test]
fn a_new_instance_is_asked_for_by_its_flag() {
    assert_eq!(parse(&["set.als"]).ok().flatten().map(|a| a.new_instance), Some(false));
    let args = parse(&["--new-instance", "set.als"]).ok().flatten();
    assert_eq!(args.as_ref().map(|a| a.new_instance), Some(true));
    assert_eq!(args.map(|a| a.source), Some(Source::Als("set.als".into())));
}

#[test]
fn a_program_in_contents_macos_of_an_app_is_in_a_bundle() {
    assert!(is_bundle_program(Path::new("/Applications/renanDAW.app/Contents/MacOS/renandaw")));
    assert!(is_bundle_program(Path::new("/Users/me/Desktop/renandaw-pr879/renanDAW.app/Contents/MacOS/renandaw")));
    assert!(!is_bundle_program(Path::new("/Users/me/renandaw/target/release/renandaw")));
    assert!(!is_bundle_program(Path::new("/Users/me/renanDAW/Contents/MacOS/renandaw")));
    assert!(!is_bundle_program(Path::new("/Contents/MacOS/renandaw")));
    assert!(!is_bundle_program(Path::new("renandaw")));
}
