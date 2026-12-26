//! The fan's geometry and motion, ported from the extension
//! (`stacks/fan-layout.ts`, `fan-model.ts`, `fan-close.ts`; numbers from
//! `tuning-fan.ts`). Offsets are from the tile's centre, +y down; angles
//! are degrees clockwise.
use super::curve::cubic;

/// `STACK_FAN_MAX_ITEMS`.
pub const MAX_ITEMS: usize = 13;
const FIRST: f64 = 85.0;
const PITCH: f64 = 64.0;
const RADIUS: f64 = 2960.0;
pub const ICON: f64 = 69.0;
/// The control's circle.
pub const BUTTON: f64 = 58.0;
pub const PILL: f64 = 28.0;
pub const PILL_PAD: f64 = 15.0;
pub const PILL_RADIUS: f64 = 5.5;
pub const FONT: f64 = 13.0;
/// From a pill's right end to its icon's centre.
pub const GAP: f64 = 35.5;
pub const PILL_MAX: f64 = 420.0;
const PILL_MIN: f64 = 64.0;
const EDGE: f64 = 12.0;
pub const OPEN_MS: f64 = 266.0;
const CLOSE_FOLDER_MS: f64 = 185.0;
const CLOSE_STACK_MS: f64 = 150.0;
/// The control's arrow, as a share of its circle.
pub const GLYPH: f64 = 0.45;

/// Slot `i` at progress `p`: its offset and angle.
pub fn slot(i: usize, p: f64) -> (f64, f64, f64) {
    let y = (p.max(0.0) * (FIRST + PITCH * i as f64)).min(RADIUS);
    (
        RADIUS - (RADIUS * RADIUS - y * y).sqrt(),
        -y,
        (y / RADIUS).asin().to_degrees(),
    )
}

fn rise(i: usize, pill: f64, side: f64) -> f64 {
    let (sin, cos) = slot(i, 1.0).2.to_radians().sin_cos();
    (side / 2.0 * (cos + sin)).max((pill + GAP) * sin + PILL / 2.0 * cos)
}

/// How many items fit under the top control, for a tile centred at `cy`
/// under a work area starting at `top` (`fanRoom`, `fanCount`).
pub fn room(cy: f64, top: f64) -> usize {
    let fits =
        |i: usize, side: f64| cy + slot(i, 1.0).1 - rise(i, PILL_MIN, side) >= top + EDGE - 1e-9;
    (0..MAX_ITEMS)
        .find(|&n| !(fits(n, ICON) && fits(n + 1, BUTTON)))
        .unwrap_or(MAX_ITEMS)
}

/// How far the fan moves (0, or left) so its icons stay inside the work
/// area's `right` edge (`fanRightExtent`, `fanShift`).
pub fn shift(cx: f64, sides: &[f64], right: f64) -> f64 {
    let extent = sides.iter().enumerate().map(|(i, side)| {
        let (dx, _, a) = slot(i, 1.0);
        let (sin, cos) = a.to_radians().sin_cos();
        dx + side / 2.0 * (cos + sin)
    });
    (right - EDGE - cx - extent.fold(0.0, f64::max)).min(0.0)
}

/// The widest pill slot `i` may have, its fan resting at `cx`, `cy` in a
/// work area with this `left` and `top` (`pillMax`).
pub fn pill_max(i: usize, cx: f64, cy: f64, left: f64, top: f64) -> f64 {
    let (dx, dy, a) = slot(i, 1.0);
    let (sin, cos) = a.to_radians().sin_cos();
    let side = ((cx + dx - PILL / 2.0 * sin - left - EDGE) / cos - GAP)
        .floor()
        .clamp(PILL_MIN, PILL_MAX);
    let above = ((cy + dy - PILL / 2.0 * cos - top - EDGE) / sin - GAP)
        .floor()
        .max(PILL_MIN);
    side.min(above)
}

/// A row while the fan moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Label scale and opacity.
    pub label: (f64, f64),
    /// Icon scale and opacity.
    pub icon: (f64, f64),
}

/// `fanCurve`.
pub fn ease(t: f64) -> f64 {
    cubic(0.42, 0.0, 0.58, 1.0, t)
}

/// `ms` into the open: progress and look.
pub fn opening(ms: f64) -> (f64, Look) {
    let p = ease(ms / OPEN_MS);
    (
        p,
        Look {
            label: (p, p * p),
            icon: (1.0, 1.0),
        },
    )
}

pub fn open_done(ms: f64) -> bool {
    ms >= OPEN_MS
}

/// `closeDuration`: a pile closes faster than a folder.
pub fn close_ms(pile: bool) -> f64 {
    if pile {
        CLOSE_STACK_MS
    } else {
        CLOSE_FOLDER_MS
    }
}

/// `ms` into a close that began at progress `from`; `pile`: the tile shows
/// a pile, not a folder (`closingProgress`, `closeLook`).
pub fn closing(ms: f64, from: f64, pile: bool) -> (f64, Look) {
    let p = (from * (1.0 - ease(ms / close_ms(pile)))).max(0.0);
    let d = if from <= 0.0 {
        1.0
    } else {
        ((from - p) / from).clamp(0.0, 1.0)
    };
    let u = d / 0.65;
    let fade = if u >= 1.0 {
        0.0
    } else {
        (1.0 + (std::f64::consts::PI * u).cos()) / 2.0
    };
    let icon = if pile {
        (1.0 - 0.09 * d, 1.0)
    } else {
        let opacity = if d <= 0.72 {
            1.0 - 0.1 * d / 0.72
        } else {
            0.9 * (1.0 - (d - 0.72) / 0.28)
        };
        (1.0 - 0.45 * d, opacity)
    };
    (
        p,
        Look {
            label: (p, from * from * fade),
            icon,
        },
    )
}
