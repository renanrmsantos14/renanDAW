// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strips of the workspace's Mixer window: Main first, then a card per track, filling the
//! window's height and scrolled sideways. The selected strip's effects are beside them
//! (`app::mixer_view`), and the switch at the foot of each strip sends the selected strip to it.

use super::*;
use crate::interaction::commands;
use crate::kit::element::{BUTTON, MIXER, SCROLL_BAR, TRACK_NAME};
use crate::session::mixer_strip;

const STRIP: f32 = 84.0;
const MAIN_STRIP: f32 = 96.0;
const GAP: f32 = 6.0;
/// A control's row, at least the 24 points a click target takes.
const LINE: f32 = 26.0;
const BAR: f32 = 3.0;
/// A strip's name row and the line under it.
const HEAD: f32 = 24.0;
const METER: f32 = 12.0;
/// The height of the held peak over a meter; a level area under [`PEAK_AT`] leaves it out.
const PEAK: f32 = 12.0;
const PEAK_AT: f32 = 72.0;
const SEND_ROW: f32 = 34.0;
/// The least room the fader keeps before the I/O section and the cue row give way to it.
const FADER_LEAST: f32 = 96.0;
/// The height a fader keeps under an open I/O section.
const FADER_UNDER_IO: f32 = 40.0;
/// The level a send starts at when its switch turns it on.
const SEND_ON_DB: f64 = -6.0;
/// The rows every strip keeps at its foot: pan, mute, solo and the send switch.
const FOOT: f32 = 3.0 * (LINE + 2.0) + SEND_ROW + 4.0;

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
        let returns_gap = if returns_at.is_some_and(|at| index >= at) { GAP } else { 0.0 };
        let left = index as f32 * (STRIP + GAP) + returns_gap;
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
    let mut placed: Vec<(&Column, Rect)> = Vec::new();
    let mut x = tracks.left() - state.scroll.x;
    // A strip's controls take clicks where the strip is drawn, never under Main or past the edge.
    let mut strips = ui.new_child(egui::UiBuilder::new().max_rect(tracks));
    strips.set_clip_rect(tracks.intersect(ui.clip_rect()));
    for (index, (number, column)) in shown.iter().enumerate() {
        if Some(index) == returns_at {
            clipped.vline(x + GAP / 2.0 - 0.5, tracks.y_range(), theme::hairline(lines.column));
            x += GAP;
        }
        let rect = Rect::from_min_size(Pos2::new(x, tracks.top()), Vec2::new(STRIP, tracks.height()));
        x += STRIP + GAP;
        placed.push((column, rect));
        if rect.right() < tracks.left() || rect.left() > tracks.right() {
            continue;
        }
        track_strip(&strips, &clipped, rect, tracks, column, *number, grid, &cx, state, actions);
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
    drops(state, grid, &painter, area, main_rect, tracks, empty, &placed);
    let spans: Vec<(&Column, egui::Rangef)> =
        placed.iter().filter(|(c, _)| c.kind != ColumnKind::Return).map(|(c, rect)| (*c, rect.x_range())).collect();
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
    placed: &[(&Column, Rect)],
) {
    let Some(probe) = state.drop.as_mut() else { return };
    if probe.clip {
        return;
    }
    for (column, rect) in placed {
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

/// The bar of the track's color along a card's top edge.
fn top_bar(painter: &egui::Painter, rect: Rect, color: Color32) {
    let size = Vec2::new((rect.width() - 16.0).max(0.0), BAR);
    painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(8.0, 0.0), size), 1.5, color);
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

/// Where a strip's level parts go: the held peak over the meter, the dB scale between the meter
/// and the fader, and the fader's value under them.
struct LevelArea {
    peak: Option<Rect>,
    meter: Rect,
    scale: Rect,
    fader: Rect,
    readout: Rect,
}

impl LevelArea {
    fn of(level: Rect) -> Self {
        let head = if level.height() < PEAK_AT { 0.0 } else { PEAK };
        let (top, bottom) = (level.top() + head + 2.0, level.bottom() - 16.0);
        let column = |left: f32, right: f32| Rect::from_x_y_ranges(left..=right, top..=bottom);
        let meter = column(level.left() + 4.0, level.left() + 4.0 + METER);
        let scale = column(meter.right() + 2.0, meter.right() + 16.0);
        let fader = column(scale.right() + 2.0, level.right() - 2.0);
        let peak =
            (head > 0.0).then(|| Rect::from_x_y_ranges(level.left()..=fader.left(), level.top()..=level.top() + head));
        let readout = Rect::from_min_max(Pos2::new(level.left(), level.bottom() - 14.0), level.max);
        Self { peak, meter, scale, fader, readout }
    }

    fn write_peak(&self, painter: &egui::Painter, peak: f32) {
        if let Some(rect) = self.peak {
            let ink = crate::kit::element::hint_ink();
            widgets::text_in(painter, rect, Align2::CENTER_CENTER, &meter::peak_text(peak), theme::mono_font(9.0), ink);
        }
    }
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
    top_bar(painter, rect, color_picker::fill(column.color, column.mute));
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
    // Where the strip has no room for the cue and A/B row, its menu offers them.
    // An open I/O section takes at least its output row, a short list and, on audio tracks, the input.
    let io = match (state.show_io, state.reserve_input) {
        (false, _) => 0.0,
        (true, false) => 44.0,
        (true, true) => 44.0 + 52.0,
    };
    let spare = rect.height() - BAR - 1.0 - 2.0 * (HEAD + 2.0) - io - FOOT - (LINE + 2.0);
    let cue_row = !column.folder && spare > FADER_LEAST;
    let in_menu = !column.folder && !cue_row;
    strip_menu(&response, column, &cx.bands, in_menu, actions);

    let inner = rect.shrink2(Vec2::new(4.0, 0.0));
    let mut top = Rows { left: inner.left(), width: inner.width(), top: rect.top() + BAR + 1.0 };
    let name = top.take(HEAD);
    let meta = top.take(HEAD);
    name_line(ui, painter, name, clip, column, cx, in_menu, state, actions);
    meta_line(ui, painter, meta, column, number, state, actions);
    if column.folder {
        return;
    }

    // From the foot up: what each row takes, and the fader has what is left.
    let send_row = Rect::from_min_max(Pos2::new(inner.left(), rect.bottom() - SEND_ROW - 4.0), inner.max);
    let foot = if cue_row { FOOT + LINE + 2.0 } else { FOOT };
    // The I/O section gives way where its output row and list do not fit over the foot.
    if state.show_io && rect.bottom() - top.top - foot >= 42.0 {
        let ports = crate::session::mixer_io::Ports {
            midi_in: cx.bands.midi_ports,
            midi_out: cx.bands.midi_output_ports,
            input_channels: grid.input_channels,
            groups: &cx.bands.outputs,
        };
        // In a window too low for both, the audio input block gives way to the fader.
        let room = rect.bottom() - top.top - foot;
        let audio = if state.reserve_input && room >= 20.0 + 20.0 + 52.0 + FADER_UNDER_IO { 52.0 } else { 0.0 };
        let routes = rect.bottom() - top.top - foot - FADER_LEAST - 22.0 - audio;
        // A group that plays into this track is not offered: that route would make a loop.
        let mut outputs = cx.bands.outputs.clone();
        outputs.retain(|(group, _)| !plays_into(grid, *group, column.track));
        mixer_strip::output_row(ui, painter, top.take(20.0), column, &outputs, id, actions);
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
        let tint = color_picker::fill(column.color, column.mute);
        let at = LevelArea::of(level);
        let meter_level = state.meters.track(track);
        let source = meter::Source::Track(track);
        let peak = meter::show_tinted(ui, painter, at.meter, &column.name, source, &meter_level, Some(tint), actions);
        at.write_peak(painter, peak);
        mixer_strip::fader_column(ui, painter, at.readout, at.fader, Some(at.scale), column, state, id, actions);
    }

    let mut rows = Rows { left: inner.left(), width: inner.width(), top: rect.bottom() - foot };
    // In a strip too short for them all, a row that would lie over the name is left out.
    let fits = |row: Rect| row.top() >= meta.bottom();
    let pan = rows.take(LINE);
    if fits(pan) {
        mixer_strip::pan_row(ui, painter, pan, column, None, state, id, actions);
    }
    let mute = rows.take(LINE);
    if fits(mute) {
        mute_button(ui, painter, mute, column, id, actions);
    }
    let half = |row: Rect, right: bool| {
        let width = (row.width() - 2.0) / 2.0;
        let left = if right { row.right() - width } else { row.left() };
        Rect::from_min_size(Pos2::new(left, row.top()), Vec2::new(width, row.height()))
    };
    let buttons = rows.take(LINE);
    let solo = if column.armable { half(buttons, false) } else { buttons };
    if fits(buttons)
        && let Some(action) =
            widgets::solo_button(ui, painter, solo, id.with("solo"), &[track.0], &column.name, column.solo)
    {
        actions.push(action);
    }
    if column.armable
        && fits(buttons)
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
    if fits(send_row) {
        send_switch(ui, painter, send_row, Some(column), grid, cx, state, actions);
    }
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
    in_menu: bool,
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
    strip_menu(&response, column, &cx.bands, in_menu, actions);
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

/// The track's menu on a strip; with `cue`, the cue and crossfader entries over it.
fn strip_menu(response: &Response, column: &Column, bands: &Bands, cue: bool, actions: &mut Vec<Action>) {
    use renandaw_engine::model::CrossfadeAssign;
    super::track_menu_with(response, column, bands, actions, |ui, actions| {
        if !cue {
            return;
        }
        let track = column.track.0;
        if crate::kit::menu::toggle(ui, "Cue on the headphones", column.cue).clicked() {
            actions.push(Action::new("track.setCue", json!({ "track": track, "cue": !column.cue })));
            ui.close();
        }
        for (side, assign, label) in [
            (CrossfadeAssign::A, "a", "Crossfader A"),
            (CrossfadeAssign::B, "b", "Crossfader B"),
            (CrossfadeAssign::Off, "off", "Crossfader off"),
        ] {
            if crate::kit::menu::item(ui, label, column.crossfade_assign == side).clicked() {
                actions.push(Action::new("track.setCrossfadeAssign", json!({ "tracks": [track], "assign": assign })));
                ui.close();
            }
        }
        crate::kit::menu::separator(ui);
    });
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
            // A folder has no channel, and a group that plays into the source would make a loop.
            if column.is_some_and(|c| c.folder || plays_into(grid, c.track, source.track)) {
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
                let lists = state.scroll_areas.len();
                mixer_strip::send_knobs(ui, painter, row, &only, state, id, actions);
                // One send has nothing to scroll: the wheel over it still scrolls the strips.
                state.scroll_areas.truncate(lists);
                // Its switch stays beside the knob, lit, to take the send away again.
                let off = Rect::from_min_size(
                    Pos2::new(row.center().x + 2.0, row.center().y - LINE / 2.0),
                    Vec2::new(row.width() / 2.0 - 2.0, LINE),
                );
                let label = format!("Stop sending {} to {target_name}", source.name);
                if route_button(ui, painter, off, id.with("off"), label, true) {
                    actions.push(commands::set_send_outright(source.track, target, f64::NEG_INFINITY));
                }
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

/// Whether `from` plays into `to`, directly or through other groups.
fn plays_into(grid: &TrackGrid, from: TrackId, to: TrackId) -> bool {
    let output = |track: &TrackId| grid.columns.iter().find(|c| c.track == *track).and_then(|c| c.output);
    std::iter::successors(output(&from), output).take(grid.columns.len()).any(|track| track == to)
}

/// A switch of the foot row: a filled dot while the route is on, a chevron up while it is not.
/// Returns whether it was clicked.
fn route_button(ui: &Ui, painter: &egui::Painter, rect: Rect, id: Id, label: String, on: bool) -> bool {
    let response = widgets::button_area(ui, rect, id, label.clone());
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
    // What a click does: the mark alone does not say it.
    response.on_hover_text(label).clicked()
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
    let selected = cx.source == TrackId::MAIN;
    let _card = card(painter, rect, "strip-main", None, selected, false);
    top_bar(painter, rect, crate::kit::element::name_ink());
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
    let name = top.take(HEAD);
    let meta = top.take(HEAD);
    // The I/O sections of every strip are shown and hidden here.
    io_button(ui, painter, meta, state, rect.height());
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
    if state.show_io && rect.bottom() - top.top - foot >= 20.0 {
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
        let at = LevelArea::of(level);
        let main_level = state.meters.main;
        let source = meter::Source::Main;
        let peak = meter::show_tinted(ui, painter, at.meter, "Main", source, &main_level, None, actions);
        at.write_peak(painter, peak);
        mixer_strip::main_fader(
            ui,
            painter,
            (at.readout, at.fader, Some(at.scale)),
            grid.main_volume_db,
            state,
            actions,
        );
    }
    let mut rows = Rows { left: inner.left(), width: inner.width(), top: rect.bottom() - foot };
    let fits = |row: Rect| row.top() >= meta.bottom();
    let crossfader = rows.take(LINE);
    if fits(crossfader) {
        mixer_strip::main_crossfader(ui, painter, crossfader, grid.main_crossfader, state, actions);
    }
    let metronome = rows.take(LINE);
    if fits(metronome) {
        main_metronome(ui, painter, metronome, (&grid.metronome, grid.click_route), actions);
    }
    if fits(send_row) {
        send_switch(ui, painter, send_row, None, grid, cx, state, actions);
    }
}
