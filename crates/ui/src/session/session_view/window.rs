// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strips of the workspace's Mixer window: Main first, then a card per track, filling the
//! window's height and scrolled sideways. The selected strip's effects are beside them
//! (`app::mixer_view`), and the switch at the foot of each strip sends the selected strip to it.

use super::*;
use crate::kit::element::{BUTTON, MIXER, SCROLL_BAR, TRACK_NAME};
use crate::session::mixer_strip;

const STRIP: f32 = 84.0;
const MAIN_STRIP: f32 = 96.0;
const GAP: f32 = 6.0;
/// A control's row, at least the 24 points a click target takes.
const LINE: f32 = 26.0;
const BAR: f32 = 3.0;
const METER: f32 = 22.0;
const SEND_ROW: f32 = 34.0;
/// The least room the fader keeps before the I/O section and the cue row give way to it.
const FADER_LEAST: f32 = 96.0;
/// The level a send starts at when its switch turns it on.
const SEND_ON_DB: f64 = -6.0;

/// What draws a strip needs beyond its column.
struct Ctx<'a> {
    bands: Bands<'a>,
    /// The strip the sends at the foot of the strips are from: the selected one, or Main.
    source: TrackId,
}

/// Draws the strips in the space left in `ui` and adds what the user asked for to `actions`.
pub(super) fn show(ui: &mut Ui, grid: &TrackGrid, state: &mut SessionViewState, actions: &mut Vec<Action>) {
    let style_class = crate::kit::element::SESSION.enter();
    let mut styled_ui = style_class.ui(ui);
    let ui = &mut *styled_ui;
    let whole = ui.available_rect_before_wrap();
    ui.allocate_rect(whole, Sense::hover());
    let painter = ui.painter_at(whole);
    let area = style_class.paint(&painter, whole).content.shrink(GAP);
    if !area.is_positive() {
        return;
    }
    let lines = Lines::read();

    let places: Vec<Place> = grid.columns.iter().filter(|c| c.kind != ColumnKind::Return).map(Column::place).collect();
    let hidden = nesting::hidden(&places, &state.folded);
    let shown: Vec<(usize, &Column)> = {
        let mut number = 0;
        grid.columns
            .iter()
            .filter_map(|column| {
                if column.kind != ColumnKind::Return {
                    number += 1;
                    if hidden.contains(&column.track) {
                        return None;
                    }
                }
                Some((number, column))
            })
            .collect()
    };
    let returns_at = shown.iter().position(|(_, c)| c.kind == ColumnKind::Return);
    state.reserve_input = grid.columns.iter().any(|c| c.plays_audio);
    state.slot_order = grid
        .columns
        .iter()
        .filter(|c| c.kind == ColumnKind::Track && !hidden.contains(&c.track))
        .map(|c| c.track)
        .collect();

    let main_rect = Rect::from_min_size(area.min, Vec2::new(MAIN_STRIP.min(area.width()), area.height()));
    let tracks = Rect::from_min_max(Pos2::new((main_rect.right() + GAP).min(area.right()), area.top()), area.max);
    // A wider gap stands between the tracks and the returns.
    let content_width = shown.len() as f32 * (STRIP + GAP) + if returns_at.is_some() { GAP } else { 0.0 };

    let fields = std::mem::take(&mut state.value_areas);
    let lists = std::mem::take(&mut state.scroll_areas);
    if ui.rect_contains_pointer(tracks) {
        let pointer = ui.ctx().pointer_hover_pos();
        let over_field = (widgets::wheel_moves_value(ui)
            && pointer.is_some_and(|pointer| fields.iter().any(|rect| rect.contains(pointer))))
            || pointer.is_some_and(|pointer| lists.iter().any(|rect| rect.contains(pointer)));
        if !over_field {
            let delta = ui.input(|i| i.smooth_scroll_delta());
            state.scroll.x -= if delta.x.abs() > delta.y.abs() { delta.x } else { delta.y };
        }
    }
    let (middle_pressed, middle_down, delta) = ui.input(|i| {
        (
            i.pointer.button_pressed(egui::PointerButton::Middle),
            i.pointer.button_down(egui::PointerButton::Middle),
            i.pointer.delta(),
        )
    });
    if middle_pressed {
        state.panning = widgets::pointer_over(ui, tracks).is_some();
    }
    state.panning &= middle_down;
    if state.panning {
        state.scroll.x -= delta.x;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if let Some(track) = state.reveal.take()
        && let Some(index) = shown.iter().position(|(_, c)| c.track == track)
    {
        let left = index as f32 * (STRIP + GAP);
        state.scroll.x = state.scroll.x.min(left).max(left + STRIP - tracks.width());
    }
    let room = crate::interaction::empty_space::empty_space_width(ui);
    let most = (content_width + room - tracks.width()).max(0.0);
    state.scroll.x = state.scroll.x.clamp(0.0, most);

    let selected = state.selected.filter(|t| *t == TrackId::MAIN || grid.columns.iter().any(|c| c.track == *t));
    let cx = Ctx {
        source: selected.unwrap_or(TrackId::MAIN),
        bands: Bands {
            outputs: grid
                .columns
                .iter()
                .filter(|c| c.kind == ColumnKind::Group && !c.folder)
                .map(|c| (c.track, c.name.clone()))
                .collect(),
            midi_ports: &grid.midi_ports,
            midi_output_ports: &grid.midi_output_ports,
            key_readers: &grid.key_readers,
            input_channels: grid.input_channels,
            tracks_copied: state.tracks_copied,
            order: grid.columns.iter().map(|c| c.track).collect(),
            header: Rect::NOTHING,
            body: Rect::NOTHING,
            mixer: tracks,
            top: 0.0,
            rows: tracks.y_range(),
            scenes: grid.scenes.len(),
            places,
            groups: grid
                .columns
                .iter()
                .filter(|c| c.kind == ColumnKind::Group)
                .map(|c| (c.track, c.name.clone()))
                .collect(),
            mapped: &grid.mapped,
            lines,
        },
    };

    main_strip(ui, &painter.with_clip_rect(main_rect), main_rect, grid, &cx, state, actions);

    let clipped = painter.with_clip_rect(tracks.intersect(painter.clip_rect()));
    let mut spans: Vec<(&Column, egui::Rangef)> = Vec::new();
    let mut x = tracks.left() - state.scroll.x;
    for (index, (number, column)) in shown.iter().enumerate() {
        if Some(index) == returns_at {
            clipped.vline(x + GAP / 2.0 - 0.5, tracks.y_range(), theme::hairline(lines.column));
            x += GAP;
        }
        let rect = Rect::from_min_size(Pos2::new(x, tracks.top()), Vec2::new(STRIP, tracks.height()));
        x += STRIP + GAP;
        if column.kind != ColumnKind::Return {
            spans.push((column, rect.x_range()));
        }
        if rect.right() < tracks.left() || rect.left() > tracks.right() {
            continue;
        }
        track_strip(ui, &clipped, rect, tracks, column, *number, grid, &cx, state, actions);
    }

    // Past the last strip: buttons that add a track, and new tracks for what is dropped there.
    let empty = Rect::from_min_max(Pos2::new(x.max(tracks.left()), tracks.top()), tracks.max);
    if empty.width() > 24.0 {
        let space = ui.interact(empty, Id::unique("session-empty-space"), Sense::click());
        let selection = state.header_tracks();
        let menu =
            crate::interaction::empty_space::EmptyMenu { selection: &selection, tracks_copied: state.tracks_copied };
        crate::interaction::empty_space::empty_space_menu(&space, &menu, actions);
        empty_space(ui, &painter, empty, actions);
    }
    // How far the strips are scrolled.
    if content_width > tracks.width() && most > 0.0 {
        let width = (tracks.width() * tracks.width() / (tracks.width() + most)).clamp(24.0, tracks.width());
        let left = tracks.left() + (tracks.width() - width) * state.scroll.x / most;
        let bar = Rect::from_min_size(Pos2::new(left, tracks.bottom() + 2.0), Vec2::new(width, 3.0));
        painter.rect_filled(bar, 1.5, SCROLL_BAR.look().background());
    }
    drops(state, grid, &painter, area, main_rect, tracks, empty, &shown);
    super::track_drag(ui, &painter.with_clip_rect(tracks), tracks.y_range(), &spans, &cx.bands, state, actions);
}

/// Offers the strips to what is being dragged: devices go onto any strip, files onto a track's,
/// and either makes a new track past the last one.
#[allow(clippy::too_many_arguments)]
fn drops(
    state: &mut SessionViewState,
    grid: &TrackGrid,
    painter: &egui::Painter,
    area: Rect,
    main_rect: Rect,
    tracks: Rect,
    empty: Rect,
    shown: &[(usize, &Column)],
) {
    let Some(probe) = state.drop.as_mut() else { return };
    if probe.clip {
        return;
    }
    let mut x = tracks.left() - state.scroll.x;
    let mut returns = false;
    for (_, column) in shown {
        if column.kind == ColumnKind::Return && !returns {
            x += GAP;
            returns = true;
        }
        let rect = Rect::from_min_size(Pos2::new(x, tracks.top()), Vec2::new(STRIP, tracks.height()));
        x += STRIP + GAP;
        if probe.devices && !probe.files || column.kind == ColumnKind::Track {
            probe.offer(rect.intersect(tracks), DropTarget::Track(column.track));
        }
    }
    if probe.devices && !probe.files {
        probe.offer(main_rect, DropTarget::Track(TrackId::MAIN));
    }
    if empty.width() > 0.0 && empty.contains(probe.pointer) {
        let scene = if grid.scenes.is_empty() { None } else { Some(0) };
        probe.offer(empty, DropTarget::NewTracks { beat: None, scene });
    }
    if let Some(target) = probe.area {
        let color = DROP_TARGET.attribute("kind", "area").look().color();
        painter.with_clip_rect(area).rect_stroke(
            target.shrink(0.5),
            8.0,
            egui::Stroke::new(1.5, color),
            StrokeKind::Inside,
        );
    }
}

/// A strip's card: its fill and edge, lit while the strip is selected.
fn card(
    painter: &egui::Painter,
    rect: Rect,
    id: &str,
    color: Option<Color32>,
    selected: bool,
    muted: bool,
) -> crate::kit::element::Entered {
    let mut el = MIXER.id(id).attribute("kind", "card").attr(Selected, selected).attr(Muted, muted);
    if let Some(color) = color {
        el = el.color(color);
    }
    let el = el.enter();
    let radius = el.radius_or(8.0);
    painter.rect_filled(rect, radius, el.background_or(el.color()));
    painter.rect_stroke(rect, radius, egui::Stroke::new(1.0, el.border()), StrokeKind::Inside);
    el
}

/// The line under a strip's name: what it is, in the face numbers are set in.
fn caption(painter: &egui::Painter, rect: Rect, text: &str) {
    widgets::text_in(
        painter,
        rect,
        Align2::CENTER_CENTER,
        text,
        theme::mono_font(theme::TEXT_SMALL),
        crate::kit::element::hint_ink(),
    );
}

/// The foot of a strip: the rest of its height, top down, for the rows under the fader.
struct Rows {
    left: f32,
    width: f32,
    top: f32,
}

impl Rows {
    fn take(&mut self, height: f32) -> Rect {
        let row = Rect::from_min_size(Pos2::new(self.left, self.top), Vec2::new(self.width, height));
        self.top += height + 2.0;
        row
    }
}

#[allow(clippy::too_many_arguments)]
fn track_strip(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    clip: Rect,
    column: &Column,
    number: usize,
    grid: &TrackGrid,
    cx: &Ctx,
    state: &mut SessionViewState,
    actions: &mut Vec<Action>,
) {
    let _work_trace = crate::kit::frame_trace::WorkSpan::new("mixer strip");
    let track = column.track;
    let id = Id::unique(("session-column", track.0));
    let painter = &painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let selected = column_selected(state, track);
    let color = color_picker::fill(column.color, false);
    let _card = card(painter, rect, &format!("strip-{}", track.0), Some(color), selected, column.mute);
    painter.rect_filled(
        Rect::from_min_size(rect.min + Vec2::new(8.0, 0.0), Vec2::new((rect.width() - 16.0).max(0.0), BAR)),
        1.5,
        color_picker::fill(column.color, column.mute),
    );
    // The whole card: a click selects, a double-click shows the devices, a right-click the
    // track's menu. The controls drawn over it keep their own clicks.
    let visible = rect.intersect(clip);
    let response = ui.interact(visible, id.with("strip"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} channel strip", column.name)));
    let (command, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
    if response.clicked() {
        if command || shift {
            select_header(state, &cx.bands.order, track, command, shift);
        } else {
            state.selected = Some(track);
            state.selected_tracks = vec![track];
            state.devices_clicked = true;
            state.track_focus = false;
            if state.selected_slot.is_some_and(|(t, _)| t != track) {
                state.selected_slot = None;
            }
        }
    }
    if response.double_clicked() {
        state.open_devices = Some(track);
    }
    track_menu_on(&response, column, &cx.bands, actions);

    let inner = rect.shrink2(Vec2::new(4.0, 0.0));
    let mut top = Rows { left: inner.left(), width: inner.width(), top: rect.top() + BAR + 1.0 };
    let meta = top.take(24.0);
    let name = top.take(24.0);
    name_line(ui, painter, name, clip, column, cx, state, actions);
    meta_line(ui, painter, meta, column, number, state, actions);
    if column.folder {
        return;
    }

    // From the foot up: what each row takes, and the fader has what is left.
    let foot = 3.0 * (LINE + 2.0) + SEND_ROW + 4.0;
    let send_row = Rect::from_min_max(Pos2::new(inner.left(), rect.bottom() - SEND_ROW - 4.0), inner.max);
    let spare = rect.bottom() - top.top - foot - (LINE + 2.0) - FADER_LEAST;
    let cue_row = spare > 0.0;
    let foot = if cue_row { foot + LINE + 2.0 } else { foot };
    if state.show_io {
        let ports = crate::session::mixer_io::Ports {
            midi_in: cx.bands.midi_ports,
            midi_out: cx.bands.midi_output_ports,
            input_channels: grid.input_channels,
            groups: &cx.bands.outputs,
        };
        let audio = if state.reserve_input { 52.0 } else { 0.0 };
        let routes = rect.bottom() - top.top - foot - FADER_LEAST - 22.0 - audio;
        mixer_strip::output_row(ui, painter, top.take(20.0), column, &cx.bands.outputs, id, actions);
        let section = top.take(routes.clamp(20.0, crate::session::mixer_io::HEIGHT));
        mixer_strip::io_scroll_area(&mut state.scroll_areas, section);
        let all = mixer_strip::io_scroll(ui, section, id, &mut state.io_scroll);
        let clipped = painter.with_clip_rect(section.intersect(painter.clip_rect()));
        crate::session::mixer_io::show_track(ui, &clipped, all, column, &ports, id, actions);
        if audio > 0.0 {
            let caption_row = top.take(12.0);
            let source = top.take(16.0);
            let buttons = top.take(18.0);
            if column.plays_audio {
                let third = buttons.width() / 3.0;
                let monitor = [0.0, 1.0, 2.0].map(|i| {
                    Some(Rect::from_min_size(
                        Pos2::new(buttons.left() + third * i, buttons.top()),
                        Vec2::new(third - 1.0, buttons.height()),
                    ))
                });
                mixer_strip::audio_block(
                    ui,
                    painter,
                    caption_row,
                    source,
                    monitor,
                    column,
                    grid.input_channels,
                    id,
                    actions,
                );
            }
        }
    }

    let fader_bottom = rect.bottom() - foot - 2.0;
    let level = Rect::from_min_max(Pos2::new(inner.left(), top.top), Pos2::new(inner.right(), fader_bottom));
    if level.height() > 24.0 {
        let meter_rect = Rect::from_min_max(
            level.min + Vec2::new(8.0, 2.0),
            Pos2::new(level.left() + 8.0 + METER, level.bottom() - 16.0),
        );
        let meter_level = state.meters.track(track);
        meter::show(ui, painter, meter_rect, &column.name, meter::Source::Track(track), &meter_level, actions);
        let fader = Rect::from_min_max(
            Pos2::new(meter_rect.right() + 6.0, level.top()),
            Pos2::new(level.right() - 2.0, level.bottom() - 16.0),
        );
        let readout = Rect::from_min_max(Pos2::new(level.left(), level.bottom() - 14.0), level.max);
        mixer_strip::fader_column(ui, painter, readout, fader, None, column, state, id, actions);
    }

    let mut rows = Rows { left: inner.left(), width: inner.width(), top: rect.bottom() - foot };
    mixer_strip::pan_row(ui, painter, rows.take(LINE), column, None, state, id, actions);
    mute_button(ui, painter, rows.take(LINE), column, id, actions);
    let half = |row: Rect, right: bool| {
        let width = (row.width() - 2.0) / 2.0;
        let left = if right { row.right() - width } else { row.left() };
        Rect::from_min_size(Pos2::new(left, row.top()), Vec2::new(width, row.height()))
    };
    let buttons = rows.take(LINE);
    let solo = if column.armable { half(buttons, false) } else { buttons };
    if let Some(action) =
        widgets::solo_button(ui, painter, solo, id.with("solo"), &[track.0], &column.name, column.solo)
    {
        actions.push(action);
    }
    if column.armable
        && let Some(action) =
            widgets::arm_button(ui, painter, half(buttons, true), id.with("arm"), track.0, &column.name, column.armed)
    {
        actions.push(action);
    }
    if cue_row {
        let more = rows.take(LINE);
        if let Some(action) =
            widgets::cue_button(ui, painter, half(more, false), id.with("cue"), track.0, &column.name, column.cue)
        {
            actions.push(action);
        }
        mixer_strip::assign_button(ui, painter, half(more, true), column, id, actions);
    }
    send_switch(ui, painter, send_row, Some(column), grid, cx, state, actions);
}

/// The track's name: a click selects, a drag moves the track, a double-click opens its devices.
#[allow(clippy::too_many_arguments)]
fn name_line(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    clip: Rect,
    column: &Column,
    cx: &Ctx,
    state: &mut SessionViewState,
    actions: &mut Vec<Action>,
) {
    let track = column.track;
    let response = ui.interact(rect.intersect(clip), Id::unique(("session-header", track.0)), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Track {}", column.name)));
    if response.drag_started_by(egui::PointerButton::Primary) {
        state.track_drag = Some(nesting::TrackDrag::new(&cx.bands.places, track, &state.header_tracks()));
    }
    if response.drag_stopped_by(egui::PointerButton::Primary)
        && let Some(dragged) = state.track_drag.take()
        && let Some(pointer) = response.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos())
    {
        state.track_drop = Some((dragged, pointer.x));
    }
    track_menu_on(&response, column, &cx.bands, actions);
    if response.clicked() {
        let (command, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
        select_header(state, &cx.bands.order, track, command, shift);
    }
    if response.double_clicked() {
        state.open_devices = Some(track);
    }
    let style = TRACK_NAME.id(&format!("track-{}", track.0)).response(&response).enter();
    let ink = style.color_or(crate::kit::element::name_ink());
    let key = Id::unique((crate::app::NAME_RECT_TRACK, u64::from(track.0)));
    if !crate::app::renaming(ui.ctx(), key) {
        widgets::text_in(painter, rect, Align2::CENTER_CENTER, &column.name, theme::ui_font(theme::TEXT), ink);
    }
    let pass = ui.ctx().cumulative_pass_nr();
    let spot = crate::app::NameSpot {
        rect,
        pass,
        fill: style.background_or(Color32::TRANSPARENT),
        text: ink,
        size: theme::TEXT,
    };
    crate::app::note_name_spot(ui.ctx(), key, spot, true);
}

/// The color swatch (a click picks another), then the track's number or kind, its fold arrow and
/// what it holds.
#[allow(clippy::too_many_arguments)]
fn meta_line(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    column: &Column,
    number: usize,
    state: &mut SessionViewState,
    actions: &mut Vec<Action>,
) {
    let track = column.track;
    let swatch = Rect::from_min_size(rect.min, Vec2::splat(24.0));
    color_picker::area(ui, swatch, Id::unique(("strip-color", track.0)), track, &column.name, column.color, actions);
    painter.rect_filled(
        Rect::from_center_size(swatch.center(), Vec2::splat(9.0)),
        2.5,
        color_picker::fill(column.color, column.mute),
    );
    let ink = crate::kit::element::hint_ink();
    let right = Rect::from_min_size(Pos2::new(rect.right() - 24.0, rect.top()), Vec2::splat(24.0));
    if column.kind == ColumnKind::Group {
        nesting::fold_arrow(
            ui,
            painter,
            right,
            Id::unique(("session-fold", track.0)),
            track,
            &column.name,
            ink,
            &mut state.folded,
        );
    } else if let Some(frozen) = &column.frozen {
        let id = Id::unique(("session-frozen", track.0));
        crate::kit::mixer_controls::frozen_mark(ui, painter, right.shrink(4.0), id, &column.name, frozen, ink);
    } else if column.plays_notes || column.plays_audio {
        crate::kit::mixer_controls::track_type(
            ui,
            painter,
            right.shrink(4.0),
            Id::unique(("session-track-type", track.0)),
            &column.name,
            (column.plays_notes, column.plays_audio),
            ink,
        );
    }
    let text = match column.kind {
        ColumnKind::Return => "Return".to_owned(),
        ColumnKind::Group => "Group".to_owned(),
        _ => format!("{number}"),
    };
    // A return has no mark at the right, so its word takes that room.
    let end = if column.kind == ColumnKind::Return { rect.right() } else { right.left() };
    let middle = Rect::from_min_max(Pos2::new(swatch.right(), rect.top()), Pos2::new(end, rect.bottom()));
    caption(painter, middle, &text);
}

/// Mute: a click turns the track off or on, a right-click solos it.
fn mute_button(ui: &Ui, painter: &egui::Painter, rect: Rect, column: &Column, id: Id, actions: &mut Vec<Action>) {
    let track = column.track;
    let label = if column.mute { format!("Turn {} on", column.name) } else { format!("Turn {} off", column.name) };
    let response = widgets::button_area(ui, rect, id.with("on"), label);
    let lit = widgets::lit_toggle_words(ui, &response, BUTTON.id("mute"), &[Checked], column.mute, "mute");
    let (fill, ink) = lit.colors();
    widgets::toggle_face(painter, rect, &lit.el, &response, fill, lit.toggle.image(lit.lit));
    let text = if column.mute { "Muted" } else { "Mute" };
    widgets::text_in(painter, rect, Align2::CENTER_CENTER, text, theme::ui_font(theme::TEXT_SMALL), ink);
    if response.clicked() {
        actions.push(Action::new("track.setMute", json!({ "tracks": [track.0], "mute": !column.mute })));
    }
    if response.secondary_clicked() {
        actions.push(Action::new(
            "track.setSolo",
            json!({ "tracks": [track.0], "solo": !column.solo, "exclusive": !column.solo }),
        ));
    }
}

/// The switch at the foot of a strip (`None` for Main): whether the selected strip goes to it.
/// Main and a group are the selected track's output; a return takes a send, a level once it is on.
#[allow(clippy::too_many_arguments)]
fn send_switch(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    column: Option<&Column>,
    grid: &TrackGrid,
    cx: &Ctx,
    state: &mut SessionViewState,
    actions: &mut Vec<Action>,
) {
    let target = column.map_or(TrackId::MAIN, |c| c.track);
    let target_name = column.map_or("Main", |c| c.name.as_str());
    let button = Rect::from_center_size(rect.center(), Vec2::new(36.0_f32.min(rect.width()), LINE));
    if target == cx.source {
        // Which strip the switches are from: a mark that is a shape, not a color.
        if target != TrackId::MAIN {
            let c = button.center();
            let points = vec![c + Vec2::new(-6.0, -3.0), c + Vec2::new(6.0, -3.0), c + Vec2::new(0.0, 5.0)];
            painter.add(egui::Shape::convex_polygon(points, crate::kit::element::name_ink(), egui::Stroke::NONE));
        }
        return;
    }
    let Some(source) = grid.columns.iter().find(|c| c.track == cx.source) else { return };
    let id = Id::unique(("send-switch", target.0));
    match column.map(|c| c.kind) {
        None | Some(ColumnKind::Group) => {
            if column.is_some_and(|c| c.folder) {
                return;
            }
            let routed = source.output == column.map(|c| c.track);
            let label = format!("Route {} to {target_name}", source.name);
            if route_button(ui, painter, button, id, label, routed) {
                let to = match column {
                    Some(c) if !routed => serde_json::Value::from(c.track.0),
                    None if routed => return,
                    _ => serde_json::Value::from("main"),
                };
                actions.push(Action::new("track.setOutput", json!({ "track": source.track.0, "to": to })));
            }
        }
        Some(_) => {
            let Some(send) = source.sends.iter().find(|s| s.target == target) else { return };
            if send.level_db.is_finite() {
                let mut only = source.clone();
                only.sends = vec![send.clone()];
                let row = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 8.0, rect.height()));
                mixer_strip::send_knobs(ui, painter, row, &only, state, id, actions);
            } else {
                let label = format!("Send {} to {target_name}", source.name);
                if route_button(ui, painter, button, id, label, false) {
                    actions.push(Action::new(
                        "track.setSend",
                        json!({ "track": source.track.0, "return": target.0, "level": SEND_ON_DB }),
                    ));
                }
            }
        }
    }
}

/// A switch of the foot row: a filled dot while the route is on, a chevron up while it is not.
/// Returns whether it was clicked.
fn route_button(ui: &Ui, painter: &egui::Painter, rect: Rect, id: Id, label: String, on: bool) -> bool {
    let response = widgets::button_area(ui, rect, id, label);
    let lit = widgets::lit_toggle_words(ui, &response, BUTTON.id("route"), &[Checked], on, "route");
    let (fill, ink) = lit.colors();
    widgets::toggle_face(painter, rect, &lit.el, &response, fill, lit.toggle.image(lit.lit));
    let c = rect.center();
    if on {
        painter.circle_filled(c, 4.0, ink);
    } else {
        let stroke = egui::Stroke::new(1.5, ink);
        painter.line_segment([c + Vec2::new(-5.0, 2.5), c + Vec2::new(0.0, -2.5)], stroke);
        painter.line_segment([c + Vec2::new(0.0, -2.5), c + Vec2::new(5.0, 2.5)], stroke);
    }
    response.clicked()
}

#[allow(clippy::too_many_arguments)]
fn main_strip(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    grid: &TrackGrid,
    cx: &Ctx,
    state: &mut SessionViewState,
    actions: &mut Vec<Action>,
) {
    let selected = state.selected.is_none_or(|t| t == TrackId::MAIN);
    let _card = card(painter, rect, "strip-main", None, selected, false);
    painter.rect_filled(
        Rect::from_min_size(rect.min + Vec2::new(8.0, 0.0), Vec2::new((rect.width() - 16.0).max(0.0), BAR)),
        1.5,
        crate::kit::element::name_ink(),
    );
    let response = ui.interact(rect, Id::unique("session-main-strip"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Select Main"));
    if response.clicked() {
        state.selected = Some(TrackId::MAIN);
        state.selected_tracks = vec![TrackId::MAIN];
        state.selected_slot = None;
        state.track_focus = false;
    }
    if response.double_clicked() {
        state.open_devices = Some(TrackId::MAIN);
    }

    let inner = rect.shrink2(Vec2::new(4.0, 0.0));
    let mut top = Rows { left: inner.left(), width: inner.width(), top: rect.top() + BAR + 1.0 };
    let meta = top.take(24.0);
    // The I/O sections of every strip are shown and hidden here.
    io_button(ui, painter, meta, state, rect.height());
    let name = top.take(24.0);
    widgets::text_in(
        painter,
        name,
        Align2::CENTER_CENTER,
        "Main",
        theme::ui_font(theme::TEXT),
        crate::kit::element::name_ink(),
    );
    caption(painter, Rect::from_min_size(meta.min, Vec2::new(meta.width() - 32.0, meta.height())), "Master");

    // The foot: the crossfader, the metronome, and the switch, level with the tracks'.
    let foot = 2.0 * (LINE + 2.0) + SEND_ROW + 4.0;
    let send_row = Rect::from_min_max(Pos2::new(inner.left(), rect.bottom() - SEND_ROW - 4.0), inner.max);
    if state.show_io {
        let routes = rect.bottom() - top.top - foot - FADER_LEAST;
        let section = top.take(routes.clamp(20.0, crate::session::mixer_io::HEIGHT));
        mixer_strip::io_scroll_area(&mut state.scroll_areas, section);
        let all = mixer_strip::io_scroll(ui, section, Id::unique("main-io"), &mut state.io_scroll);
        crate::session::mixer_io::show_main(
            &painter.with_clip_rect(section.intersect(painter.clip_rect())),
            all,
            &grid.output_device,
        );
    }
    let level =
        Rect::from_min_max(Pos2::new(inner.left(), top.top), Pos2::new(inner.right(), rect.bottom() - foot - 2.0));
    if level.height() > 24.0 {
        let meter_rect = Rect::from_min_max(
            level.min + Vec2::new(12.0, 2.0),
            Pos2::new(level.left() + 12.0 + METER, level.bottom() - 16.0),
        );
        let main_level = state.meters.main;
        meter::show(ui, painter, meter_rect, "Main", meter::Source::Main, &main_level, actions);
        let fader = Rect::from_min_max(
            Pos2::new(meter_rect.right() + 6.0, level.top()),
            Pos2::new(level.right() - 4.0, level.bottom() - 16.0),
        );
        let readout = Rect::from_min_max(Pos2::new(level.left(), level.bottom() - 14.0), level.max);
        mixer_strip::main_fader(ui, painter, (readout, fader, None), grid.main_volume_db, state, actions);
    }
    let mut rows = Rows { left: inner.left(), width: inner.width(), top: rect.bottom() - foot };
    mixer_strip::main_crossfader(ui, painter, rows.take(LINE), grid.main_crossfader, state, actions);
    main_metronome(ui, painter, rows.take(LINE), (&grid.metronome, grid.click_route), actions);
    send_switch(ui, painter, send_row, None, grid, cx, state, actions);
}
