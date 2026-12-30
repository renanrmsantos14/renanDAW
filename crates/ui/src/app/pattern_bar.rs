// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pattern the workspace works on, and its controls in the control bar: the Pattern/Song
//! switch and the picker. The Playlist, the Channel Rack and the Piano Roll all follow it.

use egui::{Color32, Id, Pos2, Rect, Ui, Vec2};
use renandaw_engine::model::{Clip, ClipId, ContentId, LaneData, Project, TrackId};
use renandaw_session::colors::PATTERNS;

use super::*;
use crate::kit::widgets;
use crate::kit::{element, menu, theme};

/// Beats of one step of the Channel Rack: a sixteenth.
pub(super) const STEP: f64 = 0.25;
/// Width of the previous and next buttons, and of a button's side inset.
const ARROW: f32 = 24.0;
const INSET: f32 = 8.0;
const PAD: f32 = 2.0;
const GAP: f32 = 2.0;
const HEIGHT: f32 = 24.0;

/// The color of the pattern at `index` among the patterns.
pub(super) fn pattern_color(index: usize) -> Color32 {
    crate::interaction::color_picker::color32(PATTERNS[index % PATTERNS.len()])
}

/// The color of the pattern `content`; `None` when it is not a pattern.
pub(super) fn pattern_tint(project: &Project, content: ContentId) -> Option<Color32> {
    project.contents.iter().filter(|c| c.is_pattern()).position(|c| c.id == content).map(pattern_color)
}

/// A pattern being renamed in the control bar.
pub(super) struct Rename {
    pattern: ContentId,
    draft: String,
    /// Whether the field still has to take the keyboard.
    focus: bool,
}

/// What the workspace keeps about patterns between frames.
#[derive(Default)]
pub(super) struct PatternFocus {
    /// The pattern picked; [`PatternFocus::current`] falls back to the first.
    pub(super) picked: Option<ContentId>,
    seen_picked: Option<ContentId>,
    seen_playing: Option<ContentId>,
    seen_clip: Option<(TrackId, ClipId)>,
    /// The channel the Piano Roll shows of a pattern that no placed block names.
    pub(super) channel: Option<TrackId>,
    pub(super) rename: Option<Rename>,
    /// The steps being painted: on or off, the gesture's id and where the pointer was.
    pub(super) paint: Option<(bool, String, Pos2)>,
    /// Painting gestures started, so each has its own undo step.
    pub(super) gestures: u64,
}

impl PatternFocus {
    /// What a tab keeps while another shows: the picks, without a drag or a rename half done.
    pub(super) fn put_aside(self) -> Self {
        Self { rename: None, paint: None, ..self }
    }

    /// The pattern picked, or the first; `None` while the project has none.
    pub(super) fn current(&self, project: &Project) -> Option<ContentId> {
        picked_or_first(project, self.picked)
    }
}

fn picked_or_first(project: &Project, picked: Option<ContentId>) -> Option<ContentId> {
    let mut patterns = project.contents.iter().filter(|c| c.is_pattern());
    let found = patterns.clone().find(|c| Some(c.id) == picked);
    found.or_else(|| patterns.next()).map(|c| c.id)
}

/// The pattern the placed block `clip` plays; `None` for a clip of no pattern.
fn pattern_of(project: &Project, clip: ClipId) -> Option<ContentId> {
    let placed = project.arrangement.lanes.iter().flat_map(|l| &l.clips).find(|c| c.id == clip)?;
    project.content(placed.content).filter(|c| c.is_pattern()).map(|c| c.id)
}

pub(super) fn label_font(ui: &Ui) -> egui::FontId {
    theme::ui_font_weight(ui.ctx(), theme::TEXT, theme::UI_BOLD)
}

/// The ring of a pattern control that has the keys.
pub(super) fn focus_ring(painter: &egui::Painter, rect: Rect, response: &egui::Response) {
    if response.has_focus() {
        let ring = egui::Stroke::new(2.0, element::accent_ink());
        painter.rect_stroke(rect, 6.0, ring, egui::StrokeKind::Inside);
    }
}

/// How many steps a pattern of `length` beats shows and is made with.
pub(super) fn steps_of(length: f64) -> u32 {
    (length / STEP).round().clamp(1.0, 256.0) as u32
}

/// Where the beats of Pattern mode, places inside the pattern, play the notes of `shown`: all of
/// them from the start of the pattern that plays, nowhere for any other.
fn heard_in_pattern(session: &Session, shown: Option<ContentId>) -> crate::detail::piano_roll::Placement {
    let playing = session.playing_pattern().filter(|id| Some(*id) == shown);
    let length = playing.and_then(|id| session.project().content(id)).map_or(0.0, |c| c.length);
    crate::detail::piano_roll::Placement { length, ..Default::default() }
}

/// One button of the pattern controls, a `button[kind="window"]`.
fn bar_button(ui: &Ui, painter: &egui::Painter, at: Rect, label: &str, on: bool) -> (egui::Response, Color32) {
    let response = widgets::button_area(ui, at, Id::unique(("pattern-bar", label)), label);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let button = element::BUTTON.attribute("kind", "window").response(&response).attr(element::Checked, on).enter();
    let ink = widgets::hover_face(ui, painter, at, &button, &response, on, 6.0);
    focus_ring(painter, at, &response);
    (response, ink)
}

/// The group's fill behind its buttons, and where the buttons go.
fn group(painter: &egui::Painter, rect: Rect, width: f32) -> Rect {
    let height = (HEIGHT + 2.0 * PAD).min(rect.height());
    let at = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - height / 2.0), Vec2::new(width, height));
    let el = element::WINDOW_SWITCH.enter();
    el.paint_with(painter, at, element::Native { radius: 0.0, fill: el.background() });
    at.shrink(PAD)
}

impl App {
    /// The project's patterns, in order, by id and name.
    pub(super) fn pattern_names(&self) -> Vec<(ContentId, String)> {
        let Some(project) = self.session().map(|s| s.project()) else { return Vec::new() };
        project.contents.iter().filter(|c| c.is_pattern()).map(|c| (c.id, c.name.clone())).collect()
    }

    pub(super) fn current_pattern(&self) -> Option<ContentId> {
        self.workspace.patterns.current(self.session()?.project())
    }

    /// Picks the pattern `by` places after the current one, going round.
    pub(super) fn step_pattern(&mut self, by: isize) {
        let patterns = self.pattern_names();
        let current = self.current_pattern();
        let Some(at) = patterns.iter().position(|p| Some(p.0) == current) else { return };
        let next = (at as isize + by).rem_euclid(patterns.len() as isize) as usize;
        self.workspace.patterns.picked = patterns.get(next).map(|p| p.0);
    }

    /// Makes an empty pattern with the current one's channels and length, or with a channel per
    /// track when there is none. [`App::run`] picks it.
    pub(super) fn new_pattern_action(&self) -> Option<Action> {
        let project = self.session()?.project();
        let current = self.current_pattern().and_then(|id| project.content(id));
        let tracks: Vec<u32> = match current {
            Some(content) => content.lanes.iter().filter_map(|l| l.target).map(|t| t.0).collect(),
            None => project
                .tracks
                .iter()
                .filter(|t| project.arrangement.lanes.iter().any(|lane| lane.track == Some(t.id)))
                .map(|t| t.id.0)
                .collect(),
        };
        let mut params = json!({ "tracks": tracks });
        if let Some(content) = current {
            params["steps"] = json!(steps_of(content.length));
        }
        Some(Action::new("pattern.create", params))
    }

    /// Starts renaming the current pattern in the control bar.
    pub(super) fn rename_current_pattern(&mut self) {
        let current = self.current_pattern();
        let Some((pattern, draft)) = self.pattern_names().into_iter().find(|p| Some(p.0) == current) else { return };
        self.workspace.patterns.rename = Some(Rename { pattern, draft, focus: true });
    }

    /// Turns pattern mode on with the current pattern, or off when it is on.
    pub(super) fn toggle_pattern_mode(&self, actions: &mut Vec<Action>) {
        let on = self.session().and_then(Session::playing_pattern).is_some();
        actions.push(self.pattern_mode_action(!on));
    }

    fn pattern_mode_action(&self, on: bool) -> Action {
        let mut params = json!({ "on": on });
        if let Some(pattern) = self.current_pattern().filter(|_| on) {
            params["pattern"] = json!(pattern.0);
        }
        Action::new("transport.setPatternMode", params)
    }

    /// Keeps the current pattern, the picked block and what pattern mode plays in step: a block
    /// picked or a pattern played by someone else becomes current, and a new current pattern
    /// drops a picked block of another and is what pattern mode plays.
    pub(super) fn sync_pattern(&mut self, actions: &mut Vec<Action>) {
        let selected = self.arrangement.selected_clip();
        let Some(session) = self.session() else { return };
        let project = session.project();
        let playing = session.playing_pattern();
        let state = &self.workspace.patterns;
        let mut picked = state.picked;
        let mut channel = state.channel;
        if selected != state.seen_clip
            && let Some((track, clip)) = selected
            && let Some(content) = pattern_of(project, clip)
        {
            picked = Some(content);
            channel = Some(track);
        }
        if playing != state.seen_playing && playing.is_some() {
            picked = playing;
        }
        let current = picked_or_first(project, picked);
        let changed = current != state.seen_picked;
        let other =
            changed && selected.and_then(|(_, clip)| pattern_of(project, clip)).is_some_and(|c| Some(c) != current);
        let follow = changed && playing.is_some() && playing != current;
        if other {
            self.arrangement.clear_selected_clip();
        }
        let state = &mut self.workspace.patterns;
        state.picked = current;
        state.seen_picked = current;
        state.seen_playing = playing;
        state.seen_clip = self.arrangement.selected_clip();
        state.channel = channel;
        if follow {
            actions.push(self.pattern_mode_action(true));
        }
    }

    /// The channel of the current pattern the Piano Roll shows when no placed block is picked.
    pub(super) fn pattern_channel(&self) -> Option<(ContentId, TrackId)> {
        let project = self.session()?.project();
        let content = project.content(self.current_pattern()?)?;
        let of = |track: TrackId| content.lanes.iter().any(|l| l.target == Some(track));
        let noted = content.lanes.iter().find(|l| !matches!(&l.data, LaneData::Notes(n) if n.is_empty()));
        let track = self
            .workspace
            .patterns
            .channel
            .filter(|t| of(*t))
            .or_else(|| noted.and_then(|l| l.target))
            .or_else(|| content.lanes.iter().find_map(|l| l.target))?;
        Some((content.id, track))
    }

    /// The Piano Roll's notes in the workspace: the picked block's, or else the current
    /// pattern's on [`App::pattern_channel`], placed or not.
    pub(super) fn piano_target(&self) -> Option<crate::detail::piano_roll::PianoClip> {
        if let Some(shown) = self.shown_clip() {
            let mut piano = self.piano_clip(Some(shown))?;
            if let detail_view::ClipRef::Arrangement(_, id) = shown {
                let session = self.session()?;
                if session.playing_pattern().is_some() {
                    piano.heard = Some(heard_in_pattern(session, pattern_of(session.project(), id)));
                }
            }
            return Some(piano);
        }
        if !self.in_workspace() {
            return None;
        }
        let (pattern, track) = self.pattern_channel()?;
        let session = self.session()?;
        let project = session.project();
        let length = project.content(pattern)?.length;
        // The pattern as one block from the start, which no clip command is run on.
        let whole = Clip::new(pattern, 0.0, length);
        let mut piano = crate::detail::piano_roll::piano_clip_from(project, track, &whole)?;
        piano.address = json!({ "track": track.0, "pattern": pattern.0 });
        piano.heard = Some(heard_in_pattern(session, Some(pattern)));
        piano.grid_menu = self.piano_grid;
        piano.grid = self.piano_grid.fixed_step(piano.bar_beats);
        Some(piano)
    }

    /// Opens the Piano Roll on `track`'s notes of the current pattern.
    pub(super) fn open_channel_notes(&mut self, track: TrackId) {
        self.pick_channel(track);
        self.open_window(crate::settings::workspace_layout::WindowKind::PianoRoll);
        self.piano_roll.focused = true;
    }

    /// Makes `track` the channel in use.
    pub(super) fn pick_channel(&mut self, track: TrackId) {
        self.workspace.patterns.channel = Some(track);
        self.arrangement.select_one(track);
        self.arrangement.clear_selected_clip();
    }

    fn pattern_mode_width(ui: &Ui) -> f32 {
        let font = label_font(ui);
        let words: f32 = ["Pattern", "Song"].iter().map(|w| widgets::text_width(ui, w, font.clone())).sum();
        (words + 4.0 * INSET + GAP + 2.0 * PAD).ceil()
    }

    fn new_button_width(&self, ui: &Ui, keys: bool) -> f32 {
        let key = self.keymap.label(crate::settings::keymap::NEW_PATTERN).filter(|_| keys);
        let key = key.map_or(0.0, |k| 6.0 + widgets::text_width(ui, &k, theme::mono_font(theme::TEXT_TINY)));
        (widgets::text_width(ui, "New", label_font(ui)) + key + 2.0 * INSET).ceil()
    }

    /// The width of the module `id`, `wide` with a long name and the keys; `None` outside the
    /// workspace.
    pub(super) fn pattern_module_width(&self, ui: &Ui, id: &str, wide: bool) -> Option<f32> {
        if !self.in_workspace() {
            return None;
        }
        match id {
            "pattern-mode" => Some(Self::pattern_mode_width(ui)),
            _ => {
                let name = if wide { 128.0 } else { 88.0 };
                Some(2.0 * ARROW + name + self.new_button_width(ui, wide) + 3.0 * GAP + 2.0 * PAD)
            }
        }
    }

    pub(super) fn pattern_mode_switch(&self, ui: &Ui, painter: &egui::Painter, rect: Rect, actions: &mut Vec<Action>) {
        let inner = group(painter, rect, Self::pattern_mode_width(ui).min(rect.width()));
        let playing = self.session().and_then(Session::playing_pattern).is_some();
        let font = label_font(ui);
        let key = self.keymap.label(crate::settings::keymap::TOGGLE_PATTERN_MODE);
        let mut left = inner.left();
        for (name, label, on) in [("Pattern", "Pattern mode", true), ("Song", "Song mode", false)] {
            let width = widgets::text_width(ui, name, font.clone()) + 2.0 * INSET;
            let at = Rect::from_min_size(Pos2::new(left, inner.top()), Vec2::new(width, inner.height()));
            left = at.right() + GAP;
            let (response, ink) = bar_button(ui, painter, at, label, playing == on);
            widgets::text_in(painter, at, egui::Align2::CENTER_CENTER, name, font.clone(), ink);
            if response.clicked() && playing != on {
                actions.push(self.pattern_mode_action(on));
            }
            response.on_hover_text(match &key {
                Some(key) => format!("{label} ({key} switches)"),
                None => label.to_string(),
            });
        }
    }

    pub(super) fn pattern_picker(
        &mut self,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        actions: &mut Vec<Action>,
    ) {
        use crate::settings::keymap as keys;
        let patterns = self.pattern_names();
        let current = self.current_pattern();
        let at = patterns.iter().position(|p| Some(p.0) == current);
        let inner = group(painter, rect, rect.width());
        let font = label_font(ui);
        let keys_shown = rect.width() >= self.pattern_module_width(ui, "pattern", true).unwrap_or(f32::MAX) - 0.5;
        let new_width = self.new_button_width(ui, keys_shown);
        let name_width = (inner.width() - 2.0 * ARROW - new_width - 3.0 * GAP).max(0.0);
        let mut left = inner.left();
        let mut slot = |width: f32| {
            let at = Rect::from_min_size(Pos2::new(left, inner.top()), Vec2::new(width, inner.height()));
            left = at.right() + GAP;
            at
        };
        let (previous, name, next, new) = (slot(ARROW), slot(name_width), slot(ARROW), slot(new_width));
        for (at, mark, label, key, by) in [
            (previous, "−", "Previous pattern", keys::PREVIOUS_PATTERN, -1),
            (next, "+", "Next pattern", keys::NEXT_PATTERN, 1),
        ] {
            let (response, ink) = bar_button(ui, painter, at, label, false);
            widgets::text_in(painter, at, egui::Align2::CENTER_CENTER, mark, font.clone(), ink);
            if response.clicked() {
                self.step_pattern(by);
            }
            response.on_hover_text(self.with_key(label, key));
        }
        match self.workspace.patterns.rename.take() {
            Some(rename) => self.rename_field(ui, name, rename, actions),
            None => self.pattern_name(ui, painter, name, &patterns, at),
        }
        let (response, ink) = bar_button(ui, painter, new, "New empty pattern", false);
        let body = new.shrink2(Vec2::new(INSET, 0.0));
        widgets::text_in(painter, body, egui::Align2::LEFT_CENTER, "New", font, ink);
        if let Some(key) = self.keymap.label(keys::NEW_PATTERN).filter(|_| keys_shown) {
            let caption = element::LABEL.attribute("kind", "caption").look().color();
            let mono = theme::mono_font(theme::TEXT_TINY);
            widgets::text_in(painter, body, egui::Align2::RIGHT_CENTER, &key, mono, caption);
        }
        if response.clicked() {
            actions.extend(self.new_pattern_action());
        }
        response.on_hover_text(self.with_key("New empty pattern", keys::NEW_PATTERN));
    }

    fn with_key(&self, label: &str, action: &str) -> String {
        match self.keymap.label(action) {
            Some(key) => format!("{label} ({key})"),
            None => label.to_string(),
        }
    }

    /// The current pattern's color and name, which opens the list of patterns.
    fn pattern_name(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        at: Rect,
        patterns: &[(ContentId, String)],
        shown: Option<usize>,
    ) {
        let name = shown.and_then(|i| patterns.get(i)).map_or("No pattern", |p| p.1.as_str());
        let (response, ink) = bar_button(ui, painter, at, &format!("Current pattern {name}"), false);
        let body = at.shrink2(Vec2::new(INSET, 0.0));
        if let Some(index) = shown {
            let swatch = Rect::from_center_size(Pos2::new(body.left() + 4.0, body.center().y), Vec2::splat(8.0));
            painter.rect_filled(swatch, 2.0, pattern_color(index));
        }
        let text = body.with_min_x(body.left() + 14.0);
        widgets::text_in(painter, text, egui::Align2::LEFT_CENTER, name, label_font(ui), ink);
        let mut picked = None;
        egui::Popup::menu(&response).show(|ui| {
            for (index, (id, name)) in patterns.iter().enumerate() {
                // The empty value keeps room for the color beside a long name.
                let entry = menu::Entry::new(name).chosen(Some(index) == shown).value("\u{2003}").show(ui);
                let swatch = Pos2::new(entry.rect.right() - 10.0, entry.rect.center().y);
                ui.painter().rect_filled(Rect::from_center_size(swatch, Vec2::splat(8.0)), 2.0, pattern_color(index));
                if entry.clicked() {
                    picked = Some(*id);
                }
            }
        });
        if picked.is_some() {
            self.workspace.patterns.picked = picked;
        }
        response.on_hover_text(name);
    }

    /// The field over the name: Enter or a click elsewhere keeps the name, Escape drops it.
    fn rename_field(&mut self, ui: &mut Ui, at: Rect, mut rename: Rename, actions: &mut Vec<Action>) {
        let id = Id::unique("pattern-rename");
        let edit = egui::TextEdit::singleline(&mut rename.draft).id(id).char_limit(64);
        let response = widgets::text_input_at(ui, at, edit);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Pattern name"));
        if std::mem::take(&mut rename.focus) {
            response.request_focus();
            // The whole name is selected, so that typing replaces it.
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let end = egui::text::CCursor::new(rename.draft.chars().count());
            let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), end);
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), id);
        } else if response.lost_focus() {
            let name = rename.draft.trim();
            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) && !name.is_empty() {
                let params = json!({ "pattern": rename.pattern.0, "name": name });
                actions.push(Action::new("pattern.rename", params));
            }
            return;
        }
        self.workspace.patterns.rename = Some(rename);
    }
}
