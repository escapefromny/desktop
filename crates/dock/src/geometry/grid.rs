//! The grid's geometry and motion, ported from the extension
//! (`stacks/grid-layout.ts`, `grid-place.ts`, `grid-model.ts`; numbers from
//! `tuning-grid.ts`).
use super::curve::cubic;

pub const PITCH: f64 = 107.0;
pub const ICON: f64 = 80.0;
pub const LABEL_MAX: f64 = 100.0;
pub const LABEL_FONT: f64 = 12.0;
pub const TITLE_FONT: f64 = 13.0;
pub const PAD_SIDE: f64 = 18.7;
const PAD_TOP: f64 = 76.0;
const PAD_BOTTOM: f64 = 75.0;
const ABOVE_TILE: f64 = 48.4;
/// The pointer under the panel: its width and height.
pub const POINTER: (f64, f64) = (26.0, 11.5);
pub const CORNER: f64 = 6.0;
const EDGE: f64 = 12.0;
pub const NOTE: f64 = 32.0;
pub const RING: f64 = 50.0;
pub const BACK: f64 = 24.0;
pub const HIGHLIGHT_RADIUS: f64 = 8.0;
const INSET: f64 = 2.0;
const COLUMN_RATIO: f64 = 1.2;
/// The share of an icon's box its art fills (`ICON_FIT_TARGET`).
const ART: f64 = 0.84;
pub const OPEN_MS: f64 = 208.0;
const OPEN_FADE_MS: f64 = 50.0;
pub const CLOSE_MS: f64 = 201.0;
const CLOSE_FADE_BELOW: f64 = 0.3;
/// The most items a grid shows (`GRID_MAX_ITEMS`); the control counts the rest.
pub const MAX_ITEMS: usize = 1000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub columns: usize,
    pub rows: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub note_top: f64,
    pub cells_left: f64,
    pub cells_top: f64,
    /// The cells' visible height, and all of it.
    pub viewport: f64,
    pub content: f64,
}

impl Layout {
    /// How far the cells scroll at most.
    pub fn scroll_max(&self) -> f64 {
        (self.content - self.viewport).max(0.0)
    }
}

/// The panel for `cells` cells (and a note band when `note`) above the
/// tile centred at `cx`, `cy` (raised with the tile), in the work area
/// `work` (x, y, width, height) (`gridRoom`, `gridLayout`, `placeGrid`).
pub fn layout(cells: usize, note: bool, cx: f64, cy: f64, work: [f64; 4]) -> Layout {
    let room_w = (work[2] - 2.0 * EDGE).max(0.0);
    let room_h = (cy - ABOVE_TILE - work[1] - EDGE).max(0.0);
    let wide = |c: usize| 2.0 * PAD_SIDE + c as f64 * PITCH;
    let mut columns = cells.min((COLUMN_RATIO * cells as f64).sqrt().ceil() as usize);
    while columns > 1 && wide(columns) > room_w {
        columns -= 1;
    }
    let rows = if columns == 0 {
        0
    } else {
        cells.div_ceil(columns)
    };
    let (top, bottom) = (PAD_TOP - PITCH / 2.0, PAD_BOTTOM - PITCH / 2.0);
    let fixed = top + if note { NOTE } else { 0.0 };
    let content = if rows == 0 {
        0.0
    } else {
        rows as f64 * PITCH + bottom
    };
    let viewport = content
        .min(PITCH + bottom)
        .max(content.min((room_h - fixed).max(0.0)));
    let width = wide(columns).max(if note { wide(2) } else { 0.0 });
    let height = fixed + if rows == 0 { bottom } else { viewport };
    // The pointer's half width stays inside the work area.
    let x = (cx - width / 2.0)
        .max(work[0] + POINTER.1)
        .min(work[0] + work[2] - POINTER.1 - width)
        .floor();
    Layout {
        columns,
        rows,
        x,
        y: (cy - ABOVE_TILE - height).floor(),
        width,
        height,
        note_top: top,
        cells_left: (width - columns as f64 * PITCH) / 2.0,
        cells_top: fixed,
        viewport,
        content,
    }
}

/// How far below an icon's centre its label's top is (`gridLabelTop`).
pub fn label_top(ascent: f64) -> f64 {
    (52.0 - ascent).max(ICON / 2.0 + 2.0)
}

/// The title's top in the panel (`gridTitleTop`).
pub fn title_top(height: f64) -> f64 {
    ((2.0 + PAD_TOP - ART * ICON / 2.0 - height) / 2.0).max(2.0)
}

/// The highlight in a cell's box: x, y, side (`gridHighlightRect`).
pub fn highlight(ascent: f64, label: f64) -> (f64, f64, f64) {
    let half = ART * ICON / 2.0;
    let bottom = half.max(label_top(ascent) + label);
    let shift = ((bottom - half) / 2.0).clamp(0.0, PAD_BOTTOM - PITCH / 2.0 + INSET);
    (INSET, INSET + shift, PITCH - 2.0 * INSET)
}

/// `ms` into the open: scale and opacity (`gridOpenCurve`, `openOpacity`).
pub fn opening(ms: f64) -> (f64, f64) {
    (
        cubic(0.32, 0.85, 0.62, 0.96, ms / OPEN_MS),
        (ms / OPEN_FADE_MS).clamp(0.0, 1.0),
    )
}

pub fn open_done(ms: f64) -> bool {
    ms >= OPEN_MS
}

/// `ms` into a close from a scale and opacity (`closingScale`,
/// `closeOpacity`).
pub fn closing(ms: f64, from: (f64, f64)) -> (f64, f64) {
    let s = (from.0 * (1.0 - cubic(0.17, 0.0, 0.48, 1.0, ms / CLOSE_MS))).max(0.0);
    (s, from.1.min(s / CLOSE_FADE_BELOW).clamp(0.0, 1.0))
}

/// The scroll position that shows cell `i`, the cells now scrolled to `at`.
pub fn reveal(l: &Layout, i: usize, at: f64) -> f64 {
    reach(l, i, at).clamp(0.0, l.scroll_max())
}

fn reach(l: &Layout, i: usize, at: f64) -> f64 {
    let row = i / l.columns.max(1);
    let top = row as f64 * PITCH;
    let bottom = if row + 1 == l.rows {
        l.content
    } else {
        top + PITCH
    };
    if top < at {
        top
    } else if bottom > at + l.viewport {
        top.min(bottom - l.viewport)
    } else {
        at
    }
}
