//! The dock's geometry and motion: ports of the extension's TypeScript
//! for a dock it no longer draws, checked against what that gave: the files
//! in `golden/` beside this crate. Pure logic, in logical pixels and
//! milliseconds.

pub mod curve;
pub mod fan;
pub mod fit;
pub mod gap;
pub mod grid;
pub mod magnify;
pub mod motion;

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_edges;

use gpui::{Bounds, Pixels, point, px, size};

/// A rectangle in logical pixels, as gpui draws it.
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Bounds<Pixels> {
    Bounds::new(
        point(px(x as f32), px(y as f32)),
        size(px(w as f32), px(h as f32)),
    )
}
