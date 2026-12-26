//! The dock's geometry and motion: ports of the extension's TypeScript
//! (`extension/src/dock/`), checked against it by the files in `golden/`
//! beside this crate. `extension/tests/dock-process-golden.test.ts` makes
//! them from the TypeScript and fails when they differ, so the two docks
//! cannot drift apart unnoticed. Pure logic, in logical pixels and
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
