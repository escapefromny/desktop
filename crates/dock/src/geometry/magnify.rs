//! The magnification curve, ported from the extension's `magnify.ts` with
//! the numbers of `tuning.ts`. The pointer's place `x` is on the resting
//! track; around it the dock is stretched by the warp
//! `W(u) = u + k·p·G((u − x)/p)` (`magnify.ts` explains it), so tiles stay
//! packed edge to edge and the one under the pointer stays under it.
use std::f64::consts::PI;

/// The default icon side at rest (`ICON_SIZE_DEFAULT`).
pub const ICON: f64 = 48.0;
/// Between neighbouring icons (`ICON_GAP`): one pitch is icon and gap.
pub const GAP: f64 = 6.0;
/// Between the icons and the background's edges (`DOCK_PADDING`).
pub const PADDING: f64 = 6.0;
/// From the screen's edge to the background (`DOCK_EDGE_MARGIN`).
pub const EDGE_MARGIN: f64 = 4.0;
/// A separator's length along the dock (`SEPARATOR_EXTENT`).
pub const SEPARATOR: f64 = 12.0;
/// The share of the icon a separator's line spans (`SEPARATOR_LENGTH_RATIO`).
pub const SEPARATOR_RATIO: f64 = 0.75;
/// A running app's dot (`INDICATOR_SIZE`).
pub const DOT: f64 = 4.0;
/// From an icon's top to its hover label (`LABEL_OFFSET`).
pub const LABEL_OFFSET: f64 = 8.0;
/// The Hann profile's radius in pitches (`PROFILE_RADIUS.hann`).
pub const RADIUS: f64 = 3.7;
/// The size icons are drawn for: the top of the magnification slider
/// (`ICON_TEXTURE_SIZE`), so a setting change never needs new pictures.
pub const TEXTURE: f64 = 128.0;
/// The background's thickness across the dock at the default icon size.
pub const THICK: f64 = PADDING + ICON + PADDING;

/// The background's thickness across the dock for resting icon size `icon`.
pub fn thick(icon: f64) -> f64 {
    PADDING + icon + PADDING
}

/// The largest scale an icon grows to for the magnification setting (0 is
/// off) at resting icon size `icon`.
pub fn max_scale_for(magnification: u32, icon: f64) -> f64 {
    (f64::from(magnification) / icon).max(1.0)
}

/// The largest scale an icon grows to for the magnification setting (0 is
/// off): `maxScale` with the icon at default rest size.
pub fn max_scale(magnification: u32) -> f64 {
    max_scale_for(magnification, ICON)
}

/// `F(d)`: the integral of the Hann profile, constant from the radius on.
fn integral(d: f64) -> f64 {
    let t = d.min(RADIUS);
    t / 2.0 + RADIUS / (2.0 * PI) * (PI * t / RADIUS).sin()
}

/// How far each end of the dock reaches out at full strength for icon size `icon`.
pub fn overhang_for(max_scale: f64, icon: f64) -> f64 {
    (max_scale - 1.0) * (icon + GAP) * integral(RADIUS)
}

/// How far each end of the dock reaches out at full strength.
pub fn overhang(max_scale: f64) -> f64 {
    overhang_for(max_scale, ICON)
}

/// The resting track and, after [`Track::compute`], the magnified one.
#[derive(Clone, Debug)]
pub struct Track {
    edges: Vec<f64>,
    pitch: f64,
    pub length: f64,
    /// Per tile: magnified centre along the dock, and scale.
    pub tiles: Vec<(f64, f64)>,
    pub start: f64,
    pub end: f64,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            edges: Vec::new(),
            pitch: ICON + GAP,
            length: 0.0,
            tiles: Vec::new(),
            start: 0.0,
            end: 0.0,
        }
    }
}

impl Track {
    /// A track of tiles `extents` long each, between the paddings, at the default icon size.
    pub fn new(extents: &[f64]) -> Track {
        Self::new_with_icon(extents, ICON)
    }

    /// A track of tiles `extents` long each, between the paddings, for resting icon size `icon`.
    pub fn new_with_icon(extents: &[f64], icon: f64) -> Track {
        let mut edges = Vec::with_capacity(extents.len() + 1);
        let mut at = PADDING;
        edges.push(at);
        for e in extents {
            at += e;
            edges.push(at);
        }
        let mut t = Track {
            edges,
            pitch: icon + GAP,
            length: at + PADDING,
            ..Track::default()
        };
        t.compute(0.0, 0.0, 1.0);
        t
    }

    fn warp(&self, u: f64, x: f64, k: f64) -> f64 {
        let p = self.pitch;
        let t = (u - x) / p;
        u + k * p * integral(t.abs()).copysign(t)
    }

    /// The track for pointer `x` (on the resting track), ramp `m` (0 at
    /// rest, 1 fully magnified) and the setting's `max_scale`.
    pub fn compute(&mut self, x: f64, m: f64, max_scale: f64) {
        let k = (max_scale - 1.0) * m;
        let w: Vec<f64> = self.edges.iter().map(|&e| self.warp(e, x, k)).collect();
        self.tiles = w
            .windows(2)
            .zip(self.edges.windows(2))
            .map(|(w, e)| ((w[0] + w[1]) / 2.0, (w[1] - w[0]) / (e[1] - e[0])))
            .collect();
        self.start = self.warp(0.0, x, k);
        self.end = self.warp(self.length, x, k);
    }

    /// Where tile `i` starts on the resting track; past the last, its end.
    pub fn edge(&self, i: usize) -> f64 {
        self.edges
            .get(i)
            .or(self.edges.last())
            .copied()
            .unwrap_or(PADDING)
    }

    /// The tile at `x` along the magnified track.
    pub fn tile_at(&self, x: f64) -> Option<usize> {
        self.tiles
            .iter()
            .zip(self.edges.windows(2))
            .position(|(&(c, s), e)| {
                let half = (e[1] - e[0]) * s / 2.0;
                x >= c - half && x < c + half
            })
    }
}
