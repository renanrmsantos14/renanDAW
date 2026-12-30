// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the pattern workspace's windows are (`docs/spec/ui-pattern-workspace.md` › Windows): which
//! are open, which lie over which, and each one's place, kept between sessions as one line of the
//! settings file. Places are whole pixels from the workspace's top left corner.

use egui::{Pos2, Rect, Vec2};

/// The smallest a window gets, where the workspace has the room.
pub const MIN_SIZE: Vec2 = Vec2::new(420.0, 200.0);
/// The workspace the windows' first places were drawn for: another size scales them.
const DRAWN_FOR: Vec2 = Vec2::new(1440.0, 812.0);
/// Larger than any screen; a number past it in the settings file is not a place.
const FARTHEST: i32 = 100_000;

/// A window of the pattern workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowKind {
    Playlist,
    ChannelRack,
    PianoRoll,
    Mixer,
}

impl WindowKind {
    /// Every window, in the order of their buttons and keys.
    pub const ALL: [Self; 4] = [Self::Playlist, Self::ChannelRack, Self::PianoRoll, Self::Mixer];

    /// Its name on its title bar and its button.
    pub fn title(self) -> &'static str {
        match self {
            Self::Playlist => "Playlist",
            Self::ChannelRack => "Channel Rack",
            Self::PianoRoll => "Piano Roll",
            Self::Mixer => "Mixer",
        }
    }

    /// Its name in the settings file and the `kind` of its theme element.
    pub fn name(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::ChannelRack => "channel-rack",
            Self::PianoRoll => "piano-roll",
            Self::Mixer => "mixer",
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Its first place, in a workspace of the size it was drawn for.
    fn home(self) -> [f32; 4] {
        match self {
            Self::Playlist => [190.0, 0.0, 1250.0, 812.0],
            Self::ChannelRack => [565.0, 252.0, 800.0, 302.0],
            Self::PianoRoll => [540.0, 292.0, 880.0, 500.0],
            Self::Mixer => [200.0, 422.0, 1230.0, 380.0],
        }
    }
}

/// One window: whether it is open, whether it fills the workspace, and its place when it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub kind: WindowKind,
    pub open: bool,
    pub filled: bool,
    /// Left, top, width and height; `None` until it is moved or resized.
    place: Option<[i32; 4]>,
}

impl Placed {
    /// Where it is in the workspace `area`: whole inside it, however small the area has become. The
    /// place kept does not change, so an area that grows back gives the window its size back.
    pub fn rect(&self, area: Rect) -> Rect {
        if self.filled {
            return area;
        }
        let rect = match self.place {
            Some([left, top, width, height]) => Rect::from_min_size(
                area.min + Vec2::new(left as f32, top as f32),
                Vec2::new(width as f32, height as f32),
            ),
            None => {
                let [left, top, width, height] = self.kind.home();
                let scale = area.size() / DRAWN_FOR;
                Rect::from_min_size(area.min + Vec2::new(left, top) * scale, Vec2::new(width, height) * scale)
            }
        };
        fit(rect, area)
    }
}

/// `rect` in whole pixels, inside `area` and no smaller than a window gets.
pub fn fit(rect: Rect, area: Rect) -> Rect {
    let room = area.size().max(Vec2::ZERO);
    let size = rect.size().max(MIN_SIZE).min(room).round();
    let last = (area.max - size).max(area.min);
    Rect::from_min_size(rect.min.max(area.min).min(last).round(), size)
}

/// The pattern workspace as it is kept: whether it shows, and its windows from back to front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceLayout {
    /// The workspace shows, in place of the Launcher and the Arrangement.
    pub shown: bool,
    windows: [Placed; 4],
}

impl Default for WorkspaceLayout {
    /// The Playlist filling the workspace, the others closed at their first places over it.
    fn default() -> Self {
        let windows = WindowKind::ALL.map(|kind| {
            let playlist = kind == WindowKind::Playlist;
            Placed { kind, open: playlist, filled: playlist, place: None }
        });
        Self { shown: false, windows }
    }
}

impl WorkspaceLayout {
    pub fn window(&self, kind: WindowKind) -> Option<&Placed> {
        self.windows.iter().find(|window| window.kind == kind)
    }

    pub fn is_open(&self, kind: WindowKind) -> bool {
        self.window(kind).is_some_and(|window| window.open)
    }

    /// The windows that can be seen, from back to front: a window behind one that fills the
    /// workspace is not among them.
    pub fn seen(&self) -> Vec<Placed> {
        let open: Vec<Placed> = self.windows.iter().filter(|window| window.open).copied().collect();
        let first = open.iter().rposition(|window| window.filled).unwrap_or(0);
        open.get(first..).unwrap_or_default().to_vec()
    }

    /// The open window in front of the others.
    pub fn front(&self) -> Option<WindowKind> {
        self.windows.iter().rev().find(|window| window.open).map(|window| window.kind)
    }

    /// Opens `kind`, in front of the others.
    pub fn open(&mut self, kind: WindowKind) {
        if let Some(at) = self.windows.iter().position(|window| window.kind == kind)
            && let Some(behind) = self.windows.get_mut(at..)
        {
            behind.rotate_left(1);
        }
        self.change(kind, |window| window.open = true);
    }

    pub fn close(&mut self, kind: WindowKind) {
        self.change(kind, |window| window.open = false);
    }

    /// Fills the workspace with `kind`, or gives it its place back.
    pub fn fill(&mut self, kind: WindowKind, filled: bool) {
        self.change(kind, |window| window.filled = filled);
    }

    /// Puts `kind` at `rect` of the workspace `area`.
    pub fn put(&mut self, kind: WindowKind, rect: Rect, area: Rect) {
        let rect = fit(rect, area).translate(-area.min.to_vec2());
        let place = [rect.left(), rect.top(), rect.width(), rect.height()].map(|n| n.round() as i32);
        self.change(kind, |window| {
            window.filled = false;
            window.place = Some(place);
        });
    }

    /// Every window as it first was, the workspace showing or not as it is.
    pub fn reset(&mut self) {
        *self = Self { shown: self.shown, ..Self::default() };
    }

    /// The Playlist alone, filling the workspace; the other windows closed, where they were.
    pub fn start_project(&mut self) {
        for kind in WindowKind::ALL {
            self.close(kind);
        }
        self.open(WindowKind::Playlist);
        self.fill(WindowKind::Playlist, true);
        self.shown = true;
    }

    fn change(&mut self, kind: WindowKind, with: impl FnOnce(&mut Placed)) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.kind == kind) {
            with(window);
        }
    }

    /// The layout as the settings file keeps it: `shown` or `hidden`, then the windows from back to
    /// front, each `name:open|closed:filled|floating:left,top,width,height`, `-` for its first place.
    pub fn to_text(&self) -> String {
        let mut text = String::from(if self.shown { "shown" } else { "hidden" });
        for window in &self.windows {
            let open = if window.open { "open" } else { "closed" };
            let filled = if window.filled { "filled" } else { "floating" };
            let place = window.place.map_or_else(|| "-".to_owned(), |place| place.map(|n| n.to_string()).join(","));
            text += &format!(" {}:{open}:{filled}:{place}", window.kind.name());
        }
        text
    }

    /// The layout `text` says; `None` when it is not one, whole.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let shown = match parts.next()? {
            "shown" => true,
            "hidden" => false,
            _ => return None,
        };
        let windows: Vec<Placed> = parts.map(parse_window).collect::<Option<_>>()?;
        let windows: [Placed; 4] = windows.try_into().ok()?;
        let whole = WindowKind::ALL.iter().all(|kind| windows.iter().any(|window| window.kind == *kind));
        whole.then_some(Self { shown, windows })
    }
}

fn parse_window(text: &str) -> Option<Placed> {
    let mut parts = text.split(':');
    let kind = WindowKind::named(parts.next()?)?;
    let open = match parts.next()? {
        "open" => true,
        "closed" => false,
        _ => return None,
    };
    let filled = match parts.next()? {
        "filled" => true,
        "floating" => false,
        _ => return None,
    };
    let place = match parts.next()? {
        "-" => None,
        place => {
            let numbers: Vec<i32> = place.split(',').map(|n| n.parse().ok()).collect::<Option<_>>()?;
            let place: [i32; 4] = numbers.try_into().ok()?;
            if place.iter().any(|n| !(0..=FARTHEST).contains(n)) {
                return None;
            }
            Some(place)
        }
    };
    parts.next().is_none().then_some(Placed { kind, open, filled, place })
}

/// `rect` moved or resized to the lines of `others` it is within `reach` of: `edges` says which of
/// its left, top, right and bottom follow the pointer. A window dragged whole keeps its size.
pub fn snap(rect: Rect, edges: [bool; 4], others: &[Rect], reach: f32) -> Rect {
    let [left, top, right, bottom] = edges;
    let xs = others.iter().flat_map(|r| [r.left(), r.right()]);
    let ys = others.iter().flat_map(|r| [r.top(), r.bottom()]);
    let (x0, x1) = snap_axis((rect.left(), rect.right()), (left, right), xs, reach);
    let (y0, y1) = snap_axis((rect.top(), rect.bottom()), (top, bottom), ys, reach);
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
}

fn snap_axis(
    (low, high): (f32, f32),
    (moves_low, moves_high): (bool, bool),
    lines: impl Iterator<Item = f32>,
    reach: f32,
) -> (f32, f32) {
    let mut nearest: Option<f32> = None;
    for line in lines {
        for (edge, moves) in [(low, moves_low), (high, moves_high)] {
            let by = line - edge;
            if moves && by.abs() <= reach && nearest.is_none_or(|n| by.abs() < n.abs()) {
                nearest = Some(by);
            }
        }
    }
    let by = nearest.unwrap_or(0.0);
    (if moves_low { low + by } else { low }, if moves_high { high + by } else { high })
}

#[cfg(test)]
#[path = "workspace_layout_tests.rs"]
mod tests;
