// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pattern workspace (`docs/spec/ui-pattern-workspace.md` › Windows): the Playlist, the Channel
//! Rack, the Piano Roll and the Mixer as windows inside the main area. Where each lies and which
//! are open is [`WorkspaceLayout`], kept in the settings; this draws them and moves them.
//!
//! The windows are layers under every menu and dialog. egui keeps the order of its layers to
//! itself, so a layer belongs to a place in the stack (the first is the furthest back), not to a
//! window: raising a window hands it another layer, and the layers never change their order.

use egui::{Align2, Context, CursorIcon, LayerId, Order, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2};

use egui::Color32;
use renandaw_engine::model::{ContentId, LaneData};

use super::*;
use crate::detail::piano_roll_ghosts;
use crate::kit::element::{self, Checked};
use crate::kit::floating;
use crate::settings::workspace_layout::{MIN_SIZE, Placed, snap};

/// The height of a window's title bar.
const TITLE: f32 = 38.0;
/// A title bar button's side.
const TOOL: f32 = 28.0;
/// How far inside a window's edge a press resizes it, and at its corners.
const EDGE: f32 = 5.0;
const CORNER: f32 = 16.0;
/// How near a dragged edge has to come to a line to rest on it.
const SNAP: f32 = 12.0;
/// How long a window takes to appear.
const OPENING: f32 = 0.16;

/// A window being moved or resized.
struct Drag {
    kind: WindowKind,
    /// The edges that follow the pointer (left, top, right, bottom).
    edges: [bool; 4],
    from: Rect,
    origin: Pos2,
}

/// What the workspace keeps between frames, its layout apart.
#[derive(Default)]
pub(super) struct Workspace {
    /// Whether the views are set up for it: the settings can turn it on from outside.
    entered: bool,
    /// The window in use, whose keys the keyboard sends.
    active: Option<WindowKind>,
    drag: Option<Drag>,
    /// The window each layer held in the last frame, from the back.
    slots: Vec<WindowKind>,
    /// Which set of layers holds the windows. egui keeps the order of its layers between runs, and
    /// has no way to say what it is: a set it kept in another order is left for a new one.
    layers: u32,
    /// The full view shown before, for the key that goes back to it.
    full_view: Option<View>,
    /// Whether the detail area was open in the full views.
    detail_before: bool,
    /// The pattern worked on.
    pub(super) patterns: super::pattern_bar::PatternFocus,
    /// The room the Piano Roll window's title bar leaves its tools this frame.
    header_slot: Option<Rect>,
}

/// A title bar narrower than this leaves the Piano Roll's title out.
const NAMED_TITLE: f32 = 560.0;

/// The widest a pattern's or track's name is shown in the title bar.
const NAME_MAX: f32 = 140.0;

/// The room the names leave the Piano Roll's title bar for its narrowest toolbar: the tool menu,
/// More and the grid value.
const TOOLS_LEAST: f32 = 160.0;

struct Heading {
    content: ContentId,
    track: TrackId,
    name: String,
    color: Color32,
    tracks: Vec<HeadingTrack>,
}

struct HeadingTrack {
    id: TrackId,
    name: String,
    notes: bool,
}

/// The layer of the window at `slot`, counted from the back, in the set of layers `set`.
fn slot_layer(set: u32, slot: usize) -> LayerId {
    LayerId::new(Order::Background, Id::unique(("workspace-window", set, slot)))
}

/// Whether egui has the layers of `set` it knows stacked as their slots are.
fn in_order(ctx: &Context, set: u32) -> bool {
    let slots: Vec<LayerId> = (0..WindowKind::ALL.len()).map(|slot| slot_layer(set, slot)).collect();
    let known: Vec<LayerId> = ctx.memory(|memory| memory.layer_ids().filter(|layer| slots.contains(layer)).collect());
    slots.starts_with(&known)
}

impl App {
    /// Whether the pattern workspace takes the full views' place.
    pub(super) fn in_workspace(&self) -> bool {
        self.settings.view.workspace.shown
    }

    /// Whether the workspace is on show with `kind` open in it.
    pub(super) fn window_open(&self, kind: WindowKind) -> bool {
        self.in_workspace() && self.settings.view.workspace.is_open(kind)
    }

    /// The window in use, while the workspace is on show.
    pub(super) fn active_window(&self) -> Option<WindowKind> {
        self.workspace.active.filter(|kind| self.window_open(*kind))
    }

    /// Brings the views in line with the settings' `shown`, after either changed.
    pub(super) fn sync_workspace(&mut self) {
        let shown = self.in_workspace();
        if shown == self.workspace.entered {
            return;
        }
        self.workspace.entered = shown;
        self.workspace.drag = None;
        if shown {
            self.workspace.full_view = Some(self.shown);
            self.workspace.detail_before = std::mem::replace(&mut self.detail_open, false);
            // Both windows' views stay up: the published view and the keys follow the one in use.
            self.playlist.get_or_insert_default();
            self.activate_window(self.settings.view.workspace.front());
        } else {
            self.workspace.active = None;
            self.playlist = None;
            self.detail_open = self.workspace.detail_before;
            // The full views have no switch for pattern mode, and it would keep the song silent.
            if self.session().and_then(Session::playing_pattern).is_some() {
                self.run(&Action::new("transport.setPatternMode", json!({ "on": false })));
            }
        }
        self.fit_view_to_workspace();
    }

    /// The Mixer window shows no clip slots, so none stays selected for the edit keys; the full
    /// view shows them. Each tab has a view of its own, which this fits when it is shown.
    pub(super) fn fit_view_to_workspace(&mut self) {
        self.view.mixer_only = self.workspace.entered;
        if self.workspace.entered {
            self.view.clear_slots();
        }
    }

    pub(super) fn enter_workspace(&mut self) {
        if !self.in_workspace() {
            self.settings.view.workspace.shown = true;
            self.settings_changed = true;
        }
        self.sync_workspace();
        self.close_large_map();
    }

    pub(super) fn leave_workspace(&mut self) {
        if self.in_workspace() {
            self.settings.view.workspace.shown = false;
            self.settings_changed = true;
        }
        self.sync_workspace();
    }

    /// The other full view, or from the workspace the one shown before it (`view.toggle`).
    pub(super) fn toggle_view(&mut self) {
        let view = match self.shown {
            _ if self.in_workspace() => self.workspace.full_view.unwrap_or(View::Session),
            View::Session => View::Arrangement,
            View::Arrangement => View::Session,
        };
        self.show_view(view, false);
    }

    /// A new project starts with the Playlist filling the workspace.
    pub(super) fn start_workspace(&mut self) {
        self.settings.view.workspace.start_project();
        self.settings_changed = true;
        self.sync_workspace();
        self.activate_window(self.settings.view.workspace.front());
    }

    /// The keyboard goes to `kind`, and the views follow it.
    fn activate_window(&mut self, kind: Option<WindowKind>) {
        self.workspace.active = kind;
        self.shown = if kind == Some(WindowKind::Mixer) { View::Session } else { View::Arrangement };
        // The Piano Roll in use has the keyboard, so its letters pick tools without a click first.
        self.piano_roll.focused = kind == Some(WindowKind::PianoRoll);
    }

    /// Shows the workspace with `kind` open, in front and in use.
    pub(super) fn open_window(&mut self, kind: WindowKind) {
        self.enter_workspace();
        self.settings.view.workspace.open(kind);
        self.settings_changed = true;
        self.activate_window(Some(kind));
    }

    pub(super) fn close_window(&mut self, kind: WindowKind) {
        self.settings.view.workspace.close(kind);
        self.settings_changed = true;
        if self.active_window().is_none() {
            self.activate_window(self.settings.view.workspace.front());
        }
    }

    /// A window's key and its button: opens it, brings it to the front when another covers it, and
    /// closes it when it is in front already.
    pub(super) fn toggle_window(&mut self, kind: WindowKind) {
        if self.in_workspace() && self.settings.view.workspace.front() == Some(kind) {
            self.close_window(kind);
        } else {
            self.open_window(kind);
        }
    }

    /// Runs one of the workspace's own keys ([`crate::settings::keymap::WORKSPACE_ACTIONS`]).
    pub(super) fn workspace_action(&mut self, action: &str, actions: &mut Vec<Action>) {
        use crate::settings::keymap as keys;
        self.close_large_map();
        // The pattern's keys do nothing outside the workspace.
        let patterns = self.in_workspace();
        match action {
            keys::TOGGLE_PATTERN_MODE if patterns => self.toggle_pattern_mode(actions),
            keys::NEXT_PATTERN if patterns => self.step_pattern(1),
            keys::PREVIOUS_PATTERN if patterns => self.step_pattern(-1),
            keys::NEW_PATTERN if patterns => actions.extend(self.new_pattern_action()),
            keys::RENAME_PATTERN if patterns => self.rename_current_pattern(),
            _ => {}
        }
        if action == keys::RESET_WINDOWS {
            self.reset_windows();
        } else if let Some(kind) = WindowKind::ALL.into_iter().find(|kind| toggle_action(*kind) == action) {
            self.toggle_window(kind);
        }
    }

    /// Puts the windows back where they start (`view.resetWindows`).
    pub(super) fn reset_windows(&mut self) {
        self.enter_workspace();
        self.settings.view.workspace.reset();
        self.settings_changed = true;
        self.activate_window(self.settings.view.workspace.front());
    }

    /// Draws the workspace in `area`: the open windows, from the back.
    pub(super) fn workspace_view(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        grid: &TrackGrid,
        progress: &[Option<f32>],
        actions: &mut Vec<Action>,
    ) {
        let ctx = ui.ctx().clone();
        self.press_on_window(&ctx);
        if !self.window_open(WindowKind::PianoRoll) {
            actions.extend(self.piano_roll.stop_audition());
            actions.extend(self.piano_roll.settle_on_hide());
            actions.extend(self.piano_roll.take_wheel_edit());
            self.piano_roll.hide();
            self.piano_roll.focused = false;
        }
        let windows = self.settings.view.workspace.seen();
        // A window that was closed fades in again when it opens.
        for kind in WindowKind::ALL {
            if !self.window_open(kind) {
                motion::toward(&ctx, opening_id(kind), false, 0.0);
            }
        }
        if windows.is_empty() {
            let keys: Vec<String> = WindowKind::ALL
                .into_iter()
                .filter_map(|kind| Some(format!("{} {}", self.window_key(kind)?, kind.title())))
                .collect();
            empty_state(ui, area, "No window is open", &keys.join("    "));
        }
        self.workspace.slots = windows.iter().map(|w| w.kind).collect();
        while !in_order(&ctx, self.workspace.layers) {
            self.workspace.layers = self.workspace.layers.wrapping_add(1);
        }
        let set = self.workspace.layers;
        for (slot, window) in windows.iter().enumerate() {
            floating::area(&ctx, slot_layer(set, slot).id, floating::Kind::Own)
                .order(Order::Background)
                .fixed_pos(window.rect(area).min)
                .default_size(window.rect(area).size())
                .constrain(false)
                .movable(false)
                .fade_in(false)
                .show(&ctx, |ui| {
                    ui.set_clip_rect(area);
                    self.workspace_window(ui, area, *window, |app, ui, body| match window.kind {
                        WindowKind::Playlist => app.playlist_view(ui, actions),
                        WindowKind::ChannelRack => app.channel_rack(ui, actions),
                        WindowKind::PianoRoll => app.piano_window(ui, body, actions),
                        WindowKind::Mixer => app.session_area(ui, body, grid, progress, actions),
                    });
                });
        }
        // Asked of every layer each frame, so that none passes another.
        for slot in 0..windows.len() {
            ctx.move_to_top(slot_layer(set, slot));
        }
        if self.workspace.drag.is_some() && !ctx.input(|i| i.pointer.any_down()) {
            self.workspace.drag = None;
            self.settings_changed = true;
        }
    }

    /// A press on a window puts it in use and in front; one that fills the workspace stays behind
    /// the others, which would be lost under it.
    fn press_on_window(&mut self, ctx: &Context) {
        let Some(at) = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()) else {
            return;
        };
        let Some(layer) = ctx.layer_id_at(at) else { return };
        let set = self.workspace.layers;
        let pressed = self
            .workspace
            .slots
            .iter()
            .enumerate()
            .find_map(|(slot, kind)| (layer == slot_layer(set, slot)).then_some(*kind));
        let Some(kind) = pressed.filter(|kind| self.window_open(*kind)) else { return };
        let layout = &mut self.settings.view.workspace;
        if layout.front() != Some(kind) && layout.window(kind).is_some_and(|w| !w.filled) {
            layout.open(kind);
            self.settings_changed = true;
        }
        if self.workspace.active != Some(kind) {
            self.activate_window(Some(kind));
        }
    }

    /// One window: its box, its title bar, `contents` in the rest, and its edges to drag.
    fn workspace_window(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        window: Placed,
        contents: impl FnOnce(&mut Self, &mut Ui, Rect),
    ) {
        let (kind, rect) = (window.kind, window.rect(area));
        let ctx = ui.ctx().clone();
        let id = window_id(kind);
        // What the layer takes the pointer over.
        ui.allocate_rect(rect, Sense::hover());
        ui.multiply_opacity(motion::toward(&ctx, opening_id(kind), true, OPENING));
        let in_use = self.workspace.active == Some(kind);
        let css_id = format!("window-{}", kind.name());
        let mut el = element::WORKSPACE_WINDOW.id(&css_id).attribute("kind", kind.name());
        if window.filled {
            el = el.attribute("filled", "");
        }
        let el = el.attr(Checked, in_use).enter();
        // The base sheet's color too, not only a theme's own: what is behind never shows through.
        let native = element::Native { radius: 0.0, fill: el.background() };
        let inner = el.paint_with(ui.painter(), rect, native);
        let mut styled_ui = el.ui(ui);
        let ui = &mut *styled_ui;

        let bar = Rect::from_min_size(inner.content.min, vec2(inner.content.width(), TITLE));
        self.window_title(ui, area, window, bar, inner.radius);
        let body = Rect::from_min_max(bar.left_bottom(), inner.content.max);
        if body.is_positive() {
            let mut child = ui.new_child(UiBuilder::new().scope_id(id.with("contents")).max_rect(body));
            child.set_clip_rect(body.intersect(area));
            contents(self, &mut child, body);
        }
        if !window.filled {
            self.window_edges(ui, area, window);
        }
    }

    fn window_title(&mut self, ui: &mut Ui, area: Rect, window: Placed, bar: Rect, radius: f32) {
        let (kind, title) = (window.kind, window.kind.title());
        let id = window_id(kind);
        let in_use = self.workspace.active == Some(kind);
        let el = element::WORKSPACE_WINDOW_TITLE.attr(Checked, in_use).enter();
        // The bar's top corners are its window's, its bottom ones square.
        let line = theme::hairline(el.border());
        let round = egui::CornerRadius { nw: radius as u8, ne: radius as u8, sw: 0, se: 0 };
        ui.painter().rect_filled(bar, round, el.background());
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, line);

        let response = ui.interact(bar, id.with("title"), Sense::click_and_drag());
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Window, true, in_use, format!("{title} window")));
        let mut right = bar.right() - 6.0;
        let mut tool = |ui: &Ui, name: String| {
            let at = Rect::from_center_size(pos2(right - TOOL / 2.0, bar.center().y), Vec2::splat(TOOL));
            right = at.left() - 2.0;
            let response =
                widgets::button_area(ui, at, id.with(("tool", at.right() as i32 - bar.right() as i32)), &name);
            let button = element::BUTTON.attribute("kind", "window-tool").response(&response).enter();
            let ink = widgets::hover_face(ui, ui.painter(), at, &button, &response, false, 6.0);
            (response.on_hover_text(name), at.center(), Stroke::new(1.3, ink))
        };
        let (close, at, stroke) = tool(ui, format!("Close {title}"));
        for y in [-1.0, 1.0] {
            ui.painter().line_segment([at + vec2(-3.5, -3.5 * y), at + vec2(3.5, 3.5 * y)], stroke);
        }
        let (fill, at, stroke) = tool(ui, format!("{} {title}", if window.filled { "Restore" } else { "Maximize" }));
        let square = Rect::from_center_size(at, Vec2::splat(9.0));
        if window.filled {
            // Two sheets: the window as it was, over the whole.
            let back = square.translate(vec2(1.5, -1.5));
            ui.painter().line_segment([back.left_top() + vec2(1.5, 0.0), back.right_top()], stroke);
            ui.painter().line_segment([back.right_top(), back.right_bottom() - vec2(0.0, 1.5)], stroke);
            ui.painter().rect_stroke(square.translate(vec2(-1.0, 1.0)), 1.5, stroke, StrokeKind::Middle);
        } else {
            ui.painter().rect_stroke(square, 1.5, stroke, StrokeKind::Middle);
        }

        let font = super::pattern_bar::label_font(ui);
        let room = Rect::from_min_max(pos2(bar.left() + 12.0, bar.top()), pos2(right - 4.0, bar.bottom()));
        if kind == WindowKind::PianoRoll {
            self.workspace.header_slot = None;
            // Short of room, the pattern's name says what the window is.
            let mut left = room.left();
            if room.width() >= NAMED_TITLE || self.piano_target().is_none() {
                widgets::text_in(ui.painter(), room, Align2::LEFT_CENTER, title, font.clone(), el.color());
                left += widgets::text_width(ui, title, font) + 12.0;
            }
            if self.piano_target().is_some() {
                let after = self.piano_heading(ui, id, room.with_min_x(left));
                let slot = Rect::from_min_max(pos2(after, bar.top()), pos2(room.right(), bar.bottom() - 1.0));
                self.workspace.header_slot = slot.is_positive().then_some(slot);
            }
        } else {
            widgets::text_in(ui.painter(), room, Align2::LEFT_CENTER, title, font, el.color());
        }

        if close.clicked() {
            self.close_window(kind);
        } else if fill.clicked() || response.double_clicked() {
            self.settings.view.workspace.fill(kind, !window.filled);
            self.settings_changed = true;
        } else if !window.filled {
            self.drag_window(&response, area, window, [false; 4]);
        }
    }

    /// The pattern or clip the Piano Roll edits, with its color, and the menu of its tracks, in
    /// `room`; the tracks holding notes are marked. Returns where they end.
    fn piano_heading(&mut self, ui: &mut Ui, id: Id, room: Rect) -> f32 {
        let Some(heading) = self.piano_heading_of() else { return room.left() };
        let mut x = room.left();
        let font = theme::ui_font_weight(ui.ctx(), theme::TEXT, theme::UI_BOLD);
        let swatch = Rect::from_center_size(pos2(x + 5.0, room.center().y), Vec2::splat(10.0));
        if swatch.right() > room.right() {
            return x;
        }
        ui.painter().rect_filled(swatch, 3.0, heading.color);
        x = swatch.right() + 7.0;
        let track = heading.tracks.iter().find(|t| t.id == heading.track);
        let track_font = theme::ui_font(theme::TEXT);
        let mut wide = widgets::text_width(ui, &heading.name, font.clone()).min(NAME_MAX);
        let mut word = track.map_or(0.0, |t| widgets::text_width(ui, &t.name, track_font.clone()).min(NAME_MAX));
        // Long names give way to the tools, each keeping up to half of what is left.
        let around = if track.is_some() { 10.0 + 30.0 + 8.0 } else { 10.0 };
        let both = (room.right() - TOOLS_LEAST - x - around).max(0.0);
        if wide + word > both {
            wide = wide.min((both / 2.0).max(both - word));
            word = word.min(both - wide);
        }
        if wide > 0.0 {
            let at = Rect::from_min_max(pos2(x, room.top()), pos2(x + wide, room.bottom()));
            let ink = element::LABEL.look().color();
            widgets::text_in(ui.painter(), at, Align2::LEFT_CENTER, &heading.name, font, ink);
            ui.interact(at, id.with("pattern"), Sense::hover()).widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Piano roll pattern {}", heading.name))
            });
            x = at.right() + 10.0;
        }
        let Some(track) = track else { return x };
        let at = Rect::from_min_size(pos2(x, room.center().y - 13.0), vec2(word + 30.0, 26.0));
        if at.right() > room.right() {
            return x;
        }
        let label = format!("Piano roll track: {}", track.name);
        let response = widgets::button_area(ui, at, id.with("track"), &label);
        let button = element::BUTTON.attribute("kind", "window-tool").response(&response).enter();
        let ink = widgets::hover_face(ui, ui.painter(), at, &button, &response, false, 6.0);
        let words = Rect::from_min_max(pos2(at.left() + 8.0, at.top()), pos2(at.left() + 8.0 + word, at.bottom()));
        widgets::text_in(ui.painter(), words, Align2::LEFT_CENTER, &track.name, track_font, ink);
        let tip = pos2(at.right() - 11.0, at.center().y);
        ui.painter().add(egui::Shape::line(
            vec![tip + vec2(-3.5, -1.5), tip + vec2(0.0, 2.0), tip + vec2(3.5, -1.5)],
            Stroke::new(1.2, ink),
        ));
        let mut picked = None;
        egui::Popup::menu(&response).show(|ui| {
            for entry in &heading.tracks {
                let name = format!("Edit track {}", entry.name);
                let item = crate::kit::menu::Entry::new(&entry.name)
                    .chosen(entry.id == heading.track)
                    .marked(entry.notes)
                    .named(&name)
                    .compact();
                if item.show(ui).clicked() {
                    picked = Some(entry.id);
                    ui.close();
                }
            }
        });
        response.on_hover_text("The track whose notes are edited; a dot marks the tracks holding notes");
        if let Some(track) = picked.filter(|t| *t != heading.track) {
            self.workspace.patterns.picked = Some(heading.content);
            self.pick_channel(track);
            self.piano_roll.focused = true;
        }
        at.right() + 8.0
    }

    /// What [`App::piano_heading`] shows.
    fn piano_heading_of(&self) -> Option<Heading> {
        let (content, track) = self.piano_content()?;
        let project = self.session()?.project();
        let of = project.content(content)?;
        let patterns = self.pattern_names();
        let color = match patterns.iter().position(|p| p.0 == content) {
            Some(index) => super::pattern_bar::pattern_color(index),
            None => self.piano_target()?.color,
        };
        let noted = |lane: &LaneData| !matches!(lane, LaneData::Notes(notes) if notes.is_empty());
        let mut tracks: Vec<HeadingTrack> = of
            .lanes
            .iter()
            .filter_map(|lane| Some((lane.target?, noted(&lane.data))))
            .map(|(id, notes)| HeadingTrack { id, name: project.shown_track_name(id), notes })
            .collect();
        if !tracks.iter().any(|t| t.id == track) {
            tracks.insert(0, HeadingTrack { id: track, name: project.shown_track_name(track), notes: false });
        }
        Some(Heading { content, track, name: of.name.clone(), color, tracks })
    }

    /// The content and track the Piano Roll edits.
    fn piano_content(&self) -> Option<(ContentId, TrackId)> {
        match self.shown_clip() {
            Some(clip) => {
                let project = self.session()?.project();
                Some((piano_roll_ghosts::clip_at(project, clip)?.content, clip.track()))
            }
            None => self.pattern_channel(),
        }
    }

    /// The strips along a window's edges and corners that resize it, over what it shows.
    fn window_edges(&mut self, ui: &Ui, area: Rect, window: Placed) {
        let rect = window.rect(area);
        let id = window_id(window.kind);
        let (long, wide) = (rect.shrink2(vec2(CORNER, 0.0)), rect.shrink2(vec2(0.0, CORNER)));
        let corner = |at: Pos2| Rect::from_center_size(at, Vec2::splat(CORNER)).intersect(rect);
        let handles = [
            ([true, false, false, false], wide.with_max_x(rect.left() + EDGE), CursorIcon::ResizeHorizontal),
            ([false, true, false, false], long.with_max_y(rect.top() + EDGE), CursorIcon::ResizeVertical),
            ([false, false, true, false], wide.with_min_x(rect.right() - EDGE), CursorIcon::ResizeHorizontal),
            ([false, false, false, true], long.with_min_y(rect.bottom() - EDGE), CursorIcon::ResizeVertical),
            ([true, true, false, false], corner(rect.left_top()), CursorIcon::ResizeNwSe),
            ([false, true, true, false], corner(rect.right_top()), CursorIcon::ResizeNeSw),
            ([true, false, false, true], corner(rect.left_bottom()), CursorIcon::ResizeNeSw),
            (
                [false, false, true, true],
                Rect::from_min_max(rect.max - Vec2::splat(CORNER), rect.max),
                CursorIcon::ResizeNwSe,
            ),
        ];
        for (index, (edges, at, cursor)) in handles.into_iter().enumerate() {
            let response = ui.interact(at, id.with(("edge", index)), Sense::drag()).on_hover_and_drag_cursor(cursor);
            if edges == [false, false, true, true] {
                let label = format!("Resize {}", window.kind.title());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, &label));
            }
            self.drag_window(&response, area, window, edges);
        }
    }

    /// Moves the window with a drag of its title bar (`edges` all false), or the edges a drag took.
    fn drag_window(&mut self, response: &egui::Response, area: Rect, window: Placed, edges: [bool; 4]) {
        let kind = window.kind;
        if response.drag_started()
            && let Some(origin) = response.ctx.input(|i| i.pointer.press_origin())
        {
            self.workspace.drag = Some(Drag { kind, edges, from: window.rect(area), origin });
        }
        let Some(pointer) = response.interact_pointer_pos().filter(|_| response.dragged()) else { return };
        let Some(drag) = self.workspace.drag.as_ref().filter(|d| d.kind == kind && d.edges == edges) else { return };
        let (from, by) = (drag.from, pointer - drag.origin);
        let layout = &mut self.settings.view.workspace;
        let mut lines: Vec<Rect> = layout.seen().iter().filter(|w| w.kind != kind).map(|w| w.rect(area)).collect();
        lines.push(area);
        let [left, top, right, bottom] = edges;
        let to = if edges == [false; 4] {
            snap(from.translate(by), [true; 4], &lines, SNAP)
        } else {
            // An edge stops at the workspace's, and where the window would be under its least size.
            let least = MIN_SIZE.min(area.size());
            let mut to = from;
            if left {
                to.min.x += by.x;
            }
            if top {
                to.min.y += by.y;
            }
            if right {
                to.max.x += by.x;
            }
            if bottom {
                to.max.y += by.y;
            }
            let mut to = snap(to, edges, &lines, SNAP);
            if left {
                to.min.x = to.min.x.min(to.max.x - least.x).max(area.left());
            }
            if top {
                to.min.y = to.min.y.min(to.max.y - least.y).max(area.top());
            }
            if right {
                to.max.x = to.max.x.max(to.min.x + least.x).min(area.right());
            }
            if bottom {
                to.max.y = to.max.y.max(to.min.y + least.y).min(area.bottom());
            }
            to
        };
        layout.put(kind, to, area);
        response.ctx.request_repaint();
    }

    /// Draws the Launcher in `area`, or the Mixer with its selected strip's effects beside it.
    pub(super) fn session_area(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        grid: &TrackGrid,
        progress: &[Option<f32>],
        actions: &mut Vec<Action>,
    ) {
        self.view.keep_selection_on_launch = !self.settings.select_on_launch;
        self.view.knobs = self.settings.mixer_controls == MixerControls::Knob;
        // Both views fold the same groups: the Arrangement view keeps them.
        self.view.folded = self.arrangement.folds.groups();
        self.view.mixer_height = self.settings.view.mixer_height as f32;
        self.view.strip_fader = self.settings.view.strip_fader as f32;
        self.view.show_io = self.settings.view.mixer_io;
        self.view.io_restore = Some(self.settings.view.mixer_io_restore as f32).filter(|h| *h > 0.0);
        self.view.double_click_does_nothing = !self.settings.view.double_click_clip;
        self.view.device_picks = self.device_picks();
        // Both views select the same tracks (#208): the Arrangement view keeps them.
        self.view.selected_tracks.clone_from(&self.arrangement.selected_tracks);
        if let Some(&first) = self.view.selected_tracks.first()
            && !self.view.selected.is_some_and(|t| self.view.selected_tracks.contains(&t))
        {
            self.view.selected = Some(first);
        }
        self.frame_trace.mark("view setup");
        if self.view.mixer_only {
            let (strips, side) = mixer_view::split(area);
            ui.scope_builder(egui::UiBuilder::new().max_rect(strips), |ui| {
                ui.set_clip_rect(strips.intersect(ui.clip_rect()));
                session_view::show(ui, grid, progress, &mut self.view, actions);
            });
            self.mixer_effects(ui, side, grid, actions);
        } else {
            session_view::show(ui, grid, progress, &mut self.view, actions);
        }
        self.arrangement.selected_tracks.clone_from(&self.view.selected_tracks);
        self.frame_trace.mark("launcher view");
        self.frame_trace.note(|| format!("launcher view, {} tracks", grid.columns.len()));
        match self.view.device_event.take() {
            Some(session_view::DeviceEvent::Pick { track, index, add, run }) => {
                self.pick_device(track, detail_view::DeviceAt::at(index), add, run);
            }
            Some(session_view::DeviceEvent::Open { track, index, plugin }) => {
                self.pick_device(track, detail_view::DeviceAt::at(index), false, false);
                if plugin {
                    actions.push(Action::new("device.openEditor", json!({ "track": track.0, "device": index })));
                }
            }
            None => {}
        }
        self.arrangement.folds.set_groups(&self.view.folded);
        self.session_view_done();
    }

    /// The Channel Rack window's contents.
    fn channel_rack(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let area = ui.max_rect().shrink(12.0);
        let Some(project) = self.session().map(|s| s.project()) else { return };
        if !project.contents.iter().any(|content| content.is_pattern()) {
            let room = area.with_max_y(area.bottom() - 40.0);
            empty_state(ui, room, "No patterns yet", "A pattern holds the steps and notes of its channels");
            let at = Rect::from_center_size(room.center() + vec2(0.0, 40.0), vec2(120.0, 28.0));
            let new = self.new_pattern_action();
            ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
                ui.vertical_centered(|ui| {
                    if crate::kit::controls::button(ui, "New pattern").clicked() {
                        actions.extend(new);
                    }
                });
            });
            return;
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        egui::ScrollArea::both().auto_shrink(false).show(&mut child, |ui| self.pattern_rack(ui, actions));
    }

    /// The Piano Roll window's contents: [`App::piano_target`].
    fn piano_window(&mut self, ui: &mut Ui, area: Rect, actions: &mut Vec<Action>) {
        let clip = self.shown_clip();
        let header = self.workspace.header_slot.take();
        self.piano_roll.set_window(true);
        let Some(mut piano) = self.piano_target() else {
            actions.extend(self.piano_roll.stop_audition());
            actions.extend(self.piano_roll.settle_on_hide());
            actions.extend(self.piano_roll.take_wheel_edit());
            self.piano_roll.hide();
            if clip.is_some() {
                empty_state(ui, area, "This clip is audio", "Double-click it in the Arrangement to edit it");
            } else {
                empty_state(ui, area, "No pattern is open", "Press F4 to make one");
            }
            return;
        };
        if let Some(session) = self.session() {
            if let Some(clip) = clip {
                piano.ghosts = piano_roll_ghosts::ghosts(session.project(), clip, self.piano_roll.ghost_source);
            } else if let Some((content, track)) = self.pattern_channel() {
                let source = self.piano_roll.ghost_source;
                piano.ghosts = piano_roll_ghosts::pattern_ghosts(session.project(), content, track, source);
            }
        }
        // A pattern has its own color in every window.
        if let Some((content, _)) = self.piano_content()
            && let Some(index) = self.pattern_names().iter().position(|p| p.0 == content)
        {
            piano.color = super::pattern_bar::pattern_color(index);
        }
        let keymap = self.keymap.clone();
        let copied = self.session().and_then(Session::copied_notes);
        let monitor = self.session().and_then(|s| s.player()).map(|p| p.monitor());
        let cx = piano_roll::Context {
            options: self.piano_roll_options(),
            keymap: &keymap,
            copied,
            playhead: monitor.as_ref().filter(|m| m.running()).map(|m| m.beat()),
            start_marker: monitor.as_ref().map(|m| m.start_beat()),
            seeks: clip.is_some(),
            header,
        };
        let editor = element::CLIP_EDITOR.enter();
        let mut styled_ui = editor.ui(ui);
        let ui = &mut *styled_ui;
        let had_keys = self.piano_roll.focused;
        let mut area = area;
        // The note tools, when shown, beside the editor.
        let beside = crate::detail::detail_view::window_tools_width();
        if self.piano_roll.tools_open && area.width() >= beside * 2.0 {
            let selected = self.piano_roll.acting().clone();
            let nothing = selected.is_empty() && self.piano_roll.span_end().is_some();
            let tools = crate::detail::midi_tools::Tools {
                address: &piano.address,
                notes: &piano.notes,
                selected: &selected,
                length: piano.length,
                bar_beats: piano.bar_beats,
                nothing,
            };
            let part = area.with_min_x(area.right() - beside);
            area.max.x = part.left();
            let midi =
                crate::detail::detail_view::MidiTools { tools: &tools, state: &mut self.piano_roll, show_tools: true };
            crate::detail::detail_view::window_tools(ui, part, midi, actions);
        }
        piano_roll::show(ui, area, &piano, &mut self.piano_roll, cx, actions);
        // The keys stay with the notes after a press on the window's title bar or on a menu too,
        // and go to the device, the browser or whatever else is pressed outside the window.
        if let Some(at) = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten())
            && let Some(layer) = ui.ctx().layer_id_at(at)
        {
            let menu = !matches!(layer.order, Order::Background | Order::Middle);
            self.piano_roll.focused |= layer == ui.layer_id() || (menu && had_keys);
        }
        drop(styled_ui);
        self.piano_roll_done();
    }
}

fn window_id(kind: WindowKind) -> Id {
    Id::unique(("workspace-window-of", kind.name()))
}

fn opening_id(kind: WindowKind) -> Id {
    Id::unique(("workspace-window-opening", kind.name()))
}

/// The key action that opens and closes `kind`.
pub(super) fn toggle_action(kind: WindowKind) -> &'static str {
    use crate::settings::keymap as keys;
    match kind {
        WindowKind::Playlist => keys::TOGGLE_PLAYLIST,
        WindowKind::ChannelRack => keys::TOGGLE_CHANNEL_RACK,
        WindowKind::PianoRoll => keys::TOGGLE_PIANO_ROLL,
        WindowKind::Mixer => keys::TOGGLE_MIXER,
    }
}

/// What a window with nothing to show says, and what to do about it.
fn empty_state(ui: &Ui, area: Rect, title: &str, hint: &str) {
    let room = area.shrink(16.0);
    let line = |by: f32| Rect::from_center_size(room.center() + vec2(0.0, by), vec2(room.width(), 20.0));
    let ink = ui.visuals().text_color();
    let faint = element::LABEL.attribute("kind", "caption").look().color();
    let font = theme::ui_font(theme::TEXT);
    let bold = super::pattern_bar::label_font(ui);
    widgets::text_in(ui.painter(), line(-11.0), Align2::CENTER_CENTER, title, bold, ink);
    widgets::text_in(ui.painter(), line(11.0), Align2::CENTER_CENTER, hint, font, faint);
}
