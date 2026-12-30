// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The channel rack: the channels of one pattern as rows of steps. Everything it does is a command.

use egui::{Color32, CornerRadius, Sense, Stroke, vec2};
use renandaw_engine::model::{ContentId, LaneData, TrackId};

use super::*;
use crate::kit::controls;
use crate::kit::theme::rgb;
use crate::kit::widgets::VOLUME_RANGE;

const STEP: f64 = 0.25;
const STEP_SIZE: egui::Vec2 = vec2(20.0, 28.0);

struct ChannelRow {
    track: TrackId,
    name: String,
    mute: bool,
    db: f64,
    pan: f32,
    on: Vec<bool>,
}

/// What the rack keeps between frames.
#[derive(Clone, Copy, Default)]
struct Rack {
    shown: Option<ContentId>,
    /// Patterns there were when "New pattern" was pressed: the one made is shown next.
    expects: Option<usize>,
}

/// One square the pointer or the keyboard switches, `lit` with `fill`.
fn cell(ui: &mut egui::Ui, size: egui::Vec2, fill: Color32, lit: bool, name: impl Fn() -> String) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, name()));
    let fill = if response.hovered() { fill.gamma_multiply(1.25) } else { fill };
    ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(3), fill);
    if response.has_focus() {
        let ring = Stroke::new(2.0, crate::kit::element::accent_ink());
        ui.painter().rect_stroke(rect, CornerRadius::same(3), ring, egui::StrokeKind::Inside);
    }
    response
}

impl App {
    pub(super) fn pattern_rack_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        // The mixer shows every strip at full height; the rack would lie over them.
        if self.shown == View::Session && self.view.mixer_only {
            return;
        }
        let Some(project) = self.session().map(|s| s.project()) else { return };
        let patterns: Vec<(ContentId, String)> =
            project.contents.iter().filter(|c| c.is_pattern()).map(|c| (c.id, c.name.clone())).collect();
        if patterns.is_empty() {
            return;
        }
        let rack_id = egui::Id::unique("pattern-rack-shown");
        let mut rack = ctx.data(|d| d.get_temp::<Rack>(rack_id)).unwrap_or_default();
        if rack.expects.is_some_and(|before| patterns.len() > before) {
            rack = Rack { shown: patterns.last().map(|p| p.0), expects: None };
        }
        let known = patterns.iter().find(|p| Some(p.0) == rack.shown);
        let Some(&(pattern, _)) = known.or(patterns.first()) else { return };
        let Some(content) = project.content(pattern) else { return };
        let steps = (content.length / STEP).round() as usize;
        let rows: Vec<ChannelRow> = content
            .lanes
            .iter()
            .filter_map(|lane| {
                let track = lane.target?;
                let LaneData::Notes(notes) = &lane.data else { return None };
                let channel = project.channel_of_track(track)?;
                let mut on = vec![false; steps];
                for note in notes.iter() {
                    if let Some(slot) = on.get_mut((note.time / STEP).round() as usize) {
                        *slot = true;
                    }
                }
                Some(ChannelRow {
                    track,
                    name: project.track(track)?.name.clone(),
                    mute: channel.mute,
                    db: crate::interaction::grid::gain_to_db(channel.volume),
                    pan: channel.pan as f32,
                    on,
                })
            })
            .collect();

        let accent = crate::kit::element::accent_ink();
        egui::Window::new("Channel rack")
            .id(egui::Id::unique("pattern-rack"))
            .default_pos([330.0, 150.0])
            .max_width(560.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (id, name) in &patterns {
                        if ui.selectable_label(*id == pattern, name).clicked() {
                            rack.shown = Some(*id);
                        }
                    }
                    if controls::button(ui, "New pattern").clicked() {
                        let tracks: Vec<u32> = rows.iter().map(|r| r.track.0).collect();
                        actions.push(Action::new("pattern.create", json!({ "tracks": tracks, "steps": steps })));
                        rack.expects = Some(patterns.len());
                    }
                });
                ui.add_space(6.0);
                for row in &rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let light = if row.mute { rgb(0x4a4a4a) } else { rgb(0x7ac74f) };
                        let what = if row.mute { "Unmute" } else { "Mute" };
                        if cell(ui, vec2(16.0, 16.0), light, !row.mute, || format!("{what} {}", row.name)).clicked() {
                            let on = json!({ "tracks": [row.track.0], "mute": !row.mute });
                            actions.push(Action::new("track.setMute", on));
                        }
                        // Inside the range, or the slider moves the value by being drawn.
                        let (mut pan, mut db) = (row.pan, row.db.clamp(VOLUME_RANGE.0, VOLUME_RANGE.1));
                        let gesture = format!("rack-{}", row.track.0);
                        ui.spacing_mut().slider_width = 44.0;
                        let slider = egui::Slider::new(&mut pan, -1.0..=1.0).show_value(false);
                        if ui.add(slider).on_hover_text(format!("Pan {:.0}%", row.pan * 100.0)).changed() {
                            let to = json!({ "tracks": [row.track.0], "pan": pan, "gesture": gesture });
                            actions.push(Action::new("track.setPan", to));
                        }
                        ui.spacing_mut().slider_width = 64.0;
                        let slider = egui::Slider::new(&mut db, VOLUME_RANGE.0..=VOLUME_RANGE.1).show_value(false);
                        if ui.add(slider).on_hover_text(format!("Volume {:.1} dB", row.db)).changed() {
                            actions.push(crate::interaction::commands::set_volume(&[row.track.0], db, true));
                        }
                        let (name, _) = ui.allocate_exact_size(vec2(76.0, STEP_SIZE.y), Sense::hover());
                        let ink = ui.visuals().text_color();
                        let font = egui::FontId::proportional(13.0);
                        ui.painter().with_clip_rect(name).text(
                            name.left_center(),
                            egui::Align2::LEFT_CENTER,
                            &row.name,
                            font,
                            ink,
                        );
                        ui.spacing_mut().item_spacing.x = 1.0;
                        for (step, on) in row.on.iter().enumerate() {
                            let idle = if (step / 4) % 2 == 0 { rgb(0x55595e) } else { rgb(0x6b5a58) };
                            let fill = if *on { accent } else { idle };
                            let label = || format!("{} step {}", row.name, step + 1);
                            if cell(ui, STEP_SIZE, fill, *on, label).clicked() {
                                let to = json!({
                                    "pattern": pattern.0, "track": row.track.0, "step": step, "on": !on,
                                });
                                actions.push(Action::new("pattern.setStep", to));
                            }
                        }
                    });
                }
            });
        ctx.data_mut(|d| d.insert_temp(rack_id, rack));
    }
}
