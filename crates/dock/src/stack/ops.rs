//! What a stack's view paints, as a list made while rendering, so the
//! layout is testable without a window.
use std::sync::Arc;

use gpui::{Bounds, Pixels, Rgba};

use crate::art::Picture;

/// How an SVG is turned: about `centre`, first shrunk to `scale` about
/// `pivot` (from the centre).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub centre: (f64, f64),
    pub degrees: f64,
    pub scale: f64,
    pub pivot: (f64, f64),
}

#[derive(Clone, Debug)]
pub enum Op {
    Image(Bounds<Pixels>, Picture),
    /// One colour, its bounds from the turn's centre; `key` names the
    /// drawing for gpui's cache.
    Svg {
        at: Bounds<Pixels>,
        key: String,
        svg: Arc<str>,
        color: Rgba,
        turn: Turn,
    },
    /// A rounded box: bounds, corner radius, colour.
    Box(Bounds<Pixels>, f64, Rgba),
    /// The grid's panel: filled, or stroked this wide.
    Panel(Outline, Option<f64>, Rgba),
    /// Everything inside is cut off at the bounds.
    Clip(Bounds<Pixels>, Vec<Op>),
}

/// A rounded box with a pointer under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
    /// The pointer's tip across, half its base, and its height.
    pub tip: (f64, f64, f64),
}

impl Outline {
    /// The same outline `d` further in, the pointer's sides staying
    /// parallel (the extension's `innerPointer`).
    pub fn inset(&self, d: f64) -> Outline {
        let (x, half, depth) = self.tip;
        let slant = half.hypot(depth);
        let (half_in, depth_in) = if half > 0.0 && depth > 0.0 {
            (
                half * (1.0 + d / depth) - d * slant / depth,
                d + depth - d * slant / half,
            )
        } else {
            (half, depth)
        };
        Outline {
            x: self.x + d,
            y: self.y + d,
            width: (self.width - 2.0 * d).max(0.0),
            height: (self.height - 2.0 * d).max(0.0),
            radius: (self.radius - d).max(0.0),
            tip: (x, half_in.max(0.0), depth_in.max(0.0)),
        }
    }
}

/// `c` (0xRRGGBBAA) with its alpha times `a`.
pub fn alpha(c: u32, a: f64) -> Rgba {
    let c = gpui::rgba(c);
    Rgba {
        a: c.a * a.clamp(0.0, 1.0) as f32,
        ..c
    }
}
