//! The screen the host describes, made safe to lay out and open windows
//! on: the protocol allows any positive size and scale, a compositor does
//! not.
use crate::protocol::Screen;

/// The largest monitor side, logical pixels.
const MAX_SIDE: f64 = 32768.0;
/// The scales a display may have.
const SCALES: (f64, f64) = (0.25, 8.0);

/// A scale within what displays have.
pub fn sane_scale(scale: f64) -> f64 {
    if scale.is_finite() {
        scale.clamp(SCALES.0, SCALES.1)
    } else {
        1.0
    }
}

fn side(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(1.0, MAX_SIDE)
    } else {
        MAX_SIDE
    }
}

/// `s` with its sizes and scale bounded and its work area inside it.
pub fn sane(s: Screen) -> Screen {
    let (width, height) = (side(s.width), side(s.height));
    let [x, y, w, h] = s.work;
    let x = if x.is_finite() {
        x.clamp(0.0, width - 1.0)
    } else {
        0.0
    };
    let y = if y.is_finite() {
        y.clamp(0.0, height - 1.0)
    } else {
        0.0
    };
    let w = if w.is_finite() {
        w.clamp(1.0, width - x)
    } else {
        width - x
    };
    let h = if h.is_finite() {
        h.clamp(1.0, height - y)
    } else {
        height - y
    };
    Screen {
        width,
        height,
        scale: sane_scale(s.scale),
        work: [x, y, w, h],
    }
}
