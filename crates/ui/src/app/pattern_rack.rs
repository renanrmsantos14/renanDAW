// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The channel rack: the channels of one pattern as rows, each with its steps, or a miniature of
//! its notes when steps cannot show them. Everything it does to the project is a command.

use egui::{Color32, Id, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use renandaw_engine::model::{ContentId, LaneData, Note, TrackId};

use super::pattern_bar::{STEP, pattern_color};
use super::*;
use crate::kit::widgets::{self, VOLUME_RANGE};
use crate::kit::{controls, element, menu, theme};

const ROW: f32 = 36.0;
/// A step's click target; its face is inset a point.
const STEP_MIN: f32 = 24.0;
const STEP_MAX: f32 = 40.0;
/// The space between groups of four steps.
const BEAT_GAP: f32 = 4.0;
const CONTROL: f32 = 24.0;
const NAME: f32 = 104.0;
const SPACE: f32 = 6.0;

struct ChannelRow {
    track: TrackId,
    name: String,
    mute: bool,
    db: f64,
    pan: f64,
    color: Color32,
    notes: Vec<Note>,
}

/// The notes as steps: which are on, and the key they share. `None` when steps cannot show them
/// all (off the grid, longer than a step, past the end, or of more than one key).
fn as_steps(notes: &[Note], steps: usize) -> Option<(Vec<bool>, Option<u8>)> {
    let mut on = vec![false; steps];
    let key = notes.first().map(|n| n.key);
    for note in notes {
        let at = note.time / STEP;
        let on_grid = (at - at.round()).abs() < 1e-6;
        if !on_grid || note.duration > STEP + 1e-6 || Some(note.key) != key {
            return None;
        }
        *on.get_mut(at.round() as usize)? = true;
    }
    Some((on, key))
}

fn focus_ring(painter: &egui::Painter, rect: Rect, response: &egui::Response) {
    if response.has_focus() {
        let ring = Stroke::new(2.0, element::accent_ink());
        painter.rect_stroke(rect, 6.0, ring, egui::StrokeKind::Inside);
    }
}

/// A rack button of `kind`, `[checked]` while `on`, painted and labeled; its ink comes back.
fn face(
    ui: &Ui,
    rect: Rect,
    response: &egui::Response,
    kind: &'static str,
    on: bool,
    radius: f32,
    label: &str,
) -> Color32 {
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let el = element::BUTTON.attribute("kind", kind).response(response).attr(element::Checked, on).enter();
    let ink = widgets::hover_face(ui, ui.painter(), rect, &el, response, on, radius);
    focus_ring(ui.painter(), rect, response);
    ink
}

/// A small dial for a value 0 to 1: dragged up and down, moved by the arrows while focused, set
/// back with a double-click. The new position, and whether a drag gave it.
fn dial(ui: &mut Ui, rect: Rect, id: Id, label: &str, value: &str, at: f32, reset: f32) -> Option<(f32, bool)> {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let text = format!("{label}: {value}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, label));
    let ink = ui.visuals().text_color();
    widgets::knob(ui.painter(), rect.center(), rect.width() - 2.0, at, ink, Some(&response));
    focus_ring(ui.painter(), rect, &response);
    let response = response.on_hover_text(text);
    if response.double_clicked() {
        return Some((reset, false));
    }
    let dragged = -response.drag_delta().y / 160.0;
    if response.dragged() && dragged != 0.0 {
        return Some(((at + dragged).clamp(0.0, 1.0), true));
    }
    let arrows = response.has_focus().then(|| {
        ui.input(|i| {
            let up = i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight);
            let down = i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft);
            f32::from(i8::from(up) - i8::from(down))
        })
    });
    arrows.filter(|step| *step != 0.0).map(|step| ((at + step * 0.02).clamp(0.0, 1.0), false))
}

/// The notes of a channel drawn small: their times across, their keys up.
fn miniature(painter: &egui::Painter, rect: Rect, notes: &[Note], length: f64, color: Color32) {
    let low = notes.iter().map(|n| n.key).min().unwrap_or(0);
    let high = notes.iter().map(|n| n.key).max().unwrap_or(0);
    let body = rect.shrink2(vec2(2.0, 6.0));
    let beat = f64::from(body.width()) / length.max(STEP);
    let span = f32::from(high.saturating_sub(low).max(1));
    for note in notes.iter().filter(|n| n.time < length) {
        let x = body.left() + (note.time * beat) as f32;
        let up = if high == low { 0.5 } else { f32::from(note.key - low) / span };
        let y = body.bottom() - 3.0 - up * (body.height() - 3.0);
        let width = ((note.duration * beat) as f32 - 1.0).clamp(2.0, (body.right() - x).max(2.0));
        painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(width, 3.0)), 1.0, color);
    }
}

impl App {
    /// The rack over the Launcher and the Arrangement, while the project has a pattern.
    pub(super) fn pattern_rack_window(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if self.current_pattern().is_none() {
            return;
        }
        egui::Window::new("Channel rack")
            .id(Id::unique("pattern-rack"))
            .default_pos([330.0, 150.0])
            .default_width(640.0)
            .resizable(false)
            .show(ctx, |ui| {
                self.pattern_list(ui, actions);
                self.pattern_rack(ui, actions);
            });
    }

    /// The patterns to pick, where no control bar picker is shown.
    fn pattern_list(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let current = self.current_pattern();
        let Some(project) = self.session().map(|s| s.project()) else { return };
        let patterns: Vec<(ContentId, String)> =
            project.contents.iter().filter(|c| c.is_pattern()).map(|c| (c.id, c.name.clone())).collect();
        ui.horizontal_wrapped(|ui| {
            for (id, name) in patterns {
                if controls::button(ui, &name).clicked() && current != Some(id) {
                    self.workspace.patterns.picked = Some(id);
                }
            }
            if controls::button(ui, "New pattern").clicked() {
                actions.extend(self.new_pattern_action());
            }
        });
        ui.add_space(SPACE);
    }

    /// The header and the channel rows of the current pattern.
    pub(super) fn pattern_rack(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let Some(pattern) = self.current_pattern() else { return };
        let index = {
            let Some(project) = self.session().map(|s| s.project()) else { return };
            project.contents.iter().filter(|c| c.is_pattern()).position(|c| c.id == pattern)
        };
        let Some(project) = self.session().map(|s| s.project()) else { return };
        let Some(content) = project.content(pattern) else { return };
        let (name, length) = (content.name.clone(), content.length);
        let swing = (project.transport.swing * 100.0).round();
        let rows: Vec<ChannelRow> = content
            .lanes
            .iter()
            .filter_map(|lane| {
                let track = lane.target?;
                let LaneData::Notes(notes) = &lane.data else { return None };
                let channel = project.channel_of_track(track)?;
                let at = project.tracks.iter().position(|t| t.id == track)?;
                let of = project.track(track)?;
                let color = crate::interaction::grid::track_color(of, at);
                Some(ChannelRow {
                    track,
                    name: of.name.clone(),
                    mute: channel.mute,
                    db: crate::interaction::grid::gain_to_db(channel.volume),
                    pan: channel.pan,
                    color: Color32::from_rgb(color.0, color.1, color.2),
                    notes: notes.to_vec(),
                })
            })
            .collect();
        let steps = (length / STEP).round().clamp(1.0, 256.0) as usize;

        self.rack_header(ui, pattern, &name, index.map(pattern_color), steps, swing, actions);
        ui.add_space(SPACE);
        if rows.is_empty() {
            let note = "This pattern has no channels. Add a track, then make a new pattern.";
            controls::note(ui, note);
            return;
        }
        let fixed = 3.0 * CONTROL + NAME + 4.0 * SPACE;
        let gaps = ((steps - 1) / 4) as f32 * BEAT_GAP;
        // Inside a scroll area the room offered may be wider than what shows.
        let room = ui.available_width().min(ui.clip_rect().right() - ui.cursor().left());
        let width = ((room - fixed - gaps) / steps as f32).clamp(STEP_MIN, STEP_MAX).floor();
        let total = fixed + gaps + width * steps as f32;
        if !ui.input(|i| i.pointer.primary_down() || i.pointer.secondary_down()) {
            self.workspace.patterns.paint = None;
        }
        for row in &rows {
            let (line, _) = ui.allocate_exact_size(vec2(total, ROW), Sense::hover());
            self.channel_row(ui, line, pattern, row, (steps, width, length), actions);
            ui.add_space(2.0);
        }
        if let (Some((_, _, last)), Some(at)) =
            (self.workspace.patterns.paint.as_mut(), ui.input(|i| i.pointer.latest_pos()))
        {
            *last = at;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rack_header(
        &mut self,
        ui: &mut Ui,
        pattern: ContentId,
        name: &str,
        color: Option<Color32>,
        steps: usize,
        swing: f64,
        actions: &mut Vec<Action>,
    ) {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width().max(360.0), CONTROL), Sense::hover());
        let ink = ui.visuals().text_color();
        let caption = element::LABEL.attribute("kind", "caption").look().color();
        let font = theme::ui_font(theme::TEXT);
        let bold = theme::ui_font_weight(ui.ctx(), theme::TEXT, theme::UI_BOLD);
        if let Some(color) = color {
            let swatch = Rect::from_center_size(pos2(line.left() + 4.0, line.center().y), Vec2::splat(8.0));
            ui.painter().rect_filled(swatch, 2.0, color);
        }
        let title = Rect::from_min_max(pos2(line.left() + 14.0, line.top()), pos2(line.left() + 134.0, line.bottom()));
        widgets::text_in(ui.painter(), title, egui::Align2::LEFT_CENTER, name, bold, ink);

        let mut left = title.right() + 2.0 * SPACE;
        let mut slot = |width: f32| {
            let at = Rect::from_min_size(pos2(left, line.top()), vec2(width, line.height()));
            left = at.right() + SPACE;
            at
        };
        let word = |ui: &Ui, at: Rect, text: &str| {
            widgets::text_in(ui.painter(), at, egui::Align2::LEFT_CENTER, text, theme::ui_font(theme::TEXT), caption);
        };
        word(ui, slot(widgets::text_width(ui, "Steps", font.clone())), "Steps");
        let at = slot(44.0);
        let mut count = steps as u32;
        let drag = egui::DragValue::new(&mut count).range(1..=256).speed(0.2);
        let field = widgets::number_input_at(ui, at, drag);
        field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Pattern length in steps"));
        if count as usize != steps {
            let mut params = json!({ "pattern": pattern.0, "steps": count });
            if field.dragged() {
                params["gesture"] = crate::interaction::commands::gesture(format_args!("rack-length-{}", pattern.0));
            }
            actions.push(Action::new("pattern.setLength", params));
        }
        word(ui, slot(widgets::text_width(ui, "Swing", font)), "Swing");
        let at = slot(72.0).shrink2(vec2(0.0, 5.0));
        let painter = ui.painter().clone();
        let id = Id::unique("rack-swing");
        if let Some((amount, dragged)) = widgets::percent_slider(ui, &painter, at, id, "Swing", swing, true) {
            let mut params = json!({ "amount": amount });
            if dragged {
                params["gesture"] = crate::interaction::commands::gesture("rack-swing");
            }
            actions.push(Action::new("transport.setSwing", params));
        }
        let mono = theme::mono_font(theme::TEXT_SMALL);
        widgets::text_in(&painter, slot(40.0), egui::Align2::LEFT_CENTER, &format!("{swing} %"), mono, caption);
    }

    fn channel_row(
        &mut self,
        ui: &mut Ui,
        line: Rect,
        pattern: ContentId,
        row: &ChannelRow,
        (steps, width, length): (usize, f32, f64),
        actions: &mut Vec<Action>,
    ) {
        let mut left = line.left();
        let mut slot = |width: f32, height: f32| {
            let at = Rect::from_min_size(pos2(left, line.center().y - height / 2.0), vec2(width, height));
            left = at.right() + SPACE;
            at
        };
        let track = row.track;

        // The mute light: a filled dot while the channel sounds, a ring while muted.
        let at = slot(CONTROL, CONTROL);
        let response = ui.interact(at, Id::unique(("rack-mute", track.0)), Sense::click());
        let what = if row.mute { "Unmute" } else { "Mute" };
        let ink = face(ui, at, &response, "light", !row.mute, 6.0, &format!("{what} {}", row.name));
        if row.mute {
            ui.painter().circle_stroke(at.center(), 4.0, Stroke::new(1.5, ink));
        } else {
            ui.painter().circle_filled(at.center(), 4.5, ink);
        }
        if response.clicked() {
            actions.push(Action::new("track.setMute", json!({ "tracks": [track.0], "mute": !row.mute })));
        }

        let pan = (row.pan as f32 + 1.0) / 2.0;
        let id = Id::unique(("rack-pan", track.0));
        let label = format!("Pan {}", row.name);
        let shown = widgets::format_pan(row.pan);
        if let Some((to, dragged)) = dial(ui, slot(CONTROL, CONTROL), id, &label, &shown, pan, 0.5) {
            let mut params = json!({ "tracks": [track.0], "pan": f64::from(to) * 2.0 - 1.0 });
            if dragged {
                params["gesture"] = crate::interaction::commands::gesture(format_args!("rack-pan-{}", track.0));
            }
            actions.push(Action::new("track.setPan", params));
        }
        let db = row.db.clamp(VOLUME_RANGE.0, VOLUME_RANGE.1);
        let span = VOLUME_RANGE.1 - VOLUME_RANGE.0;
        let to_position = |db: f64| ((db - VOLUME_RANGE.0) / span) as f32;
        let id = Id::unique(("rack-volume", track.0));
        let label = format!("Volume {}", row.name);
        let shown = format!("{db:.1} dB");
        let at = slot(CONTROL, CONTROL);
        if let Some((to, dragged)) = dial(ui, at, id, &label, &shown, to_position(db), to_position(0.0)) {
            let db = VOLUME_RANGE.0 + f64::from(to) * span;
            actions.push(crate::interaction::commands::set_volume(&[track.0], db, dragged));
        }

        self.channel_name(ui, slot(NAME, ROW - 6.0), row, actions);

        let start = left;
        match as_steps(&row.notes, steps) {
            Some((on, key)) => {
                for (step, on) in on.into_iter().enumerate() {
                    let x = start + step as f32 * width + (step / 4) as f32 * BEAT_GAP;
                    let at = Rect::from_min_size(pos2(x, line.top() + 1.0), vec2(width, ROW - 2.0));
                    self.step_cell(ui, at, pattern, row, (step, on, key), actions);
                }
            }
            None => {
                let at = Rect::from_min_max(pos2(start, line.top() + 1.0), pos2(line.right(), line.bottom() - 1.0));
                let response = ui.interact(at, Id::unique(("rack-notes", track.0)), Sense::click());
                face(ui, at, &response, "notes", false, 6.0, &format!("{} notes", row.name));
                miniature(ui.painter(), at, &row.notes, length, row.color);
                if response.clicked() {
                    self.open_channel_notes(track);
                }
                response.on_hover_text("Open in the Piano Roll");
            }
        }
    }

    /// One step: a left press or drag turns steps on, a right one off, one undo step for each
    /// drag. A key press on a focused step switches it.
    fn step_cell(
        &mut self,
        ui: &mut Ui,
        at: Rect,
        pattern: ContentId,
        row: &ChannelRow,
        (step, on, key): (usize, bool, Option<u8>),
        actions: &mut Vec<Action>,
    ) {
        let response = ui.interact(at, Id::unique(("rack-step", row.track.0, step)), Sense::click_and_drag());
        let kind = if (step / 4) % 2 == 0 { "step" } else { "step-shade" };
        let label = format!("{} step {}", row.name, step + 1);
        let visual = at.shrink(1.0);
        face(ui, visual, &response, kind, on, 5.0, &label);
        if on {
            let lit = if response.hovered() { row.color.gamma_multiply(1.15) } else { row.color };
            ui.painter().rect_filled(visual, 5.0, lit);
            // A second cue beside the color: a mark at the foot of a lit step.
            let mark = Rect::from_center_size(pos2(visual.center().x, visual.bottom() - 5.0), vec2(8.0, 2.0));
            ui.painter().rect_filled(mark, 1.0, theme::text_on(row.color));
            focus_ring(ui.painter(), visual, &response);
        }

        let set = |value: bool, gesture: Option<&str>| {
            let mut params = json!({ "pattern": pattern.0, "track": row.track.0, "step": step, "on": value });
            if let Some(key) = key {
                params["key"] = json!(key);
            }
            if let Some(gesture) = gesture {
                params["gesture"] = json!(gesture);
            }
            Action::new("pattern.setStep", params)
        };
        let (pointer, left, right) = ui.input(|i| {
            let pressed = |b| i.pointer.button_pressed(b);
            (i.pointer.latest_pos(), pressed(egui::PointerButton::Primary), pressed(egui::PointerButton::Secondary))
        });
        let state = &mut self.workspace.patterns;
        if (left || right) && response.contains_pointer() {
            state.gestures += 1;
            let gesture = format!("rack-steps-{}", state.gestures);
            state.paint = pointer.map(|p| (left, gesture, p));
        }
        match (&state.paint, pointer) {
            (Some((value, gesture, from)), Some(to)) => {
                // Where the pointer went since the last frame, so a fast drag skips no step.
                let across = at.x_range().intersects(egui::Rangef::new(from.x.min(to.x), from.x.max(to.x)));
                if across && at.y_range().contains(to.y) && ui.clip_rect().contains(to) && *value != on {
                    actions.push(set(*value, Some(gesture)));
                }
            }
            _ => {
                // The keyboard, or a screen reader: a pointer's click already acted on its press.
                if response.clicked() && !response.clicked_by(egui::PointerButton::Primary) {
                    actions.push(set(!on, None));
                }
            }
        }
    }

    /// The channel's name: a click shows its instrument, a right-click has its menu.
    fn channel_name(&mut self, ui: &mut Ui, at: Rect, row: &ChannelRow, actions: &mut Vec<Action>) {
        let track = row.track;
        let response = ui.interact(at, Id::unique(("rack-name", track.0)), Sense::click());
        let selected = self.pattern_channel().is_some_and(|(_, t)| t == track);
        let ink = face(ui, at, &response, "channel", selected, 6.0, &format!("Channel {}", row.name));
        let dot = Rect::from_center_size(pos2(at.left() + 10.0, at.center().y), vec2(4.0, at.height() - 14.0));
        ui.painter().rect_filled(dot, 2.0, row.color);
        let text = Rect::from_min_max(pos2(at.left() + 18.0, at.top()), pos2(at.right() - 6.0, at.bottom()));
        widgets::text_in(ui.painter(), text, egui::Align2::LEFT_CENTER, &row.name, theme::ui_font(theme::TEXT), ink);
        if response.clicked() {
            self.pick_channel(track);
            self.show_devices_of(track);
        }

        let draft_id = Id::unique(("rack-rename", track.0));
        let mut notes = false;
        let mut color = false;
        let menu_open = egui::Popup::context_menu(&response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                if menu::entry(ui, "Piano Roll", None, true).clicked() {
                    notes = true;
                    ui.close();
                }
                let mut draft = ui.data(|d| d.get_temp::<String>(draft_id)).unwrap_or_else(|| row.name.clone());
                let edit = egui::TextEdit::singleline(&mut draft).desired_width(140.0).char_limit(64);
                let field = widgets::text_input(ui, edit);
                field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Track name"));
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.data_mut(|d| d.insert_temp(draft_id, draft.clone()));
                if (menu::entry(ui, "Rename", None, !draft.trim().is_empty()).clicked() || entered)
                    && !draft.trim().is_empty()
                {
                    let params = json!({ "track": track.0, "name": draft.trim() });
                    actions.push(Action::new("track.rename", params));
                    ui.close();
                }
                if menu::entry(ui, "Color…", None, true).clicked() {
                    color = true;
                    ui.close();
                }
            })
            .is_some();
        if !menu_open {
            ui.data_mut(|d| d.remove::<String>(draft_id));
        }
        if notes {
            self.open_channel_notes(track);
        }
        if color {
            self.open_color_window(Some(vec![track]));
        }
        response.on_hover_text(&row.name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_show_only_notes_of_one_key_on_the_grid() {
        let step = |time, key| Note::new(time, STEP, key, 0.8);
        assert_eq!(as_steps(&[step(0.5, 36)], 4), Some((vec![false, false, true, false], Some(36))));
        assert_eq!(as_steps(&[], 2), Some((vec![false, false], None)));
        for notes in [
            vec![step(0.1, 36)],
            vec![step(0.0, 36), step(0.25, 38)],
            vec![Note::new(0.0, 1.0, 36, 0.8)],
            vec![step(1.0, 36)],
        ] {
            assert_eq!(as_steps(&notes, 4), None, "{notes:?}");
        }
    }
}
