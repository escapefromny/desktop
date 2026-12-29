//! The room that opens between tiles for something dragged onto the dock.
//! It grows and shrinks smoothly, and as it moves along, one closes as the
//! next opens.
use super::magnify::{GAP, ICON};

pub const WIDTH: f64 = ICON + GAP;
/// How fast it follows, ms: 95 % of the way in three of these.
const EASE: f64 = 45.0;
/// Closer than this to where it is going, it is there.
const SNAP: f64 = 0.1;

#[derive(Clone, Debug)]
pub struct Gap {
    place: Option<usize>,
    /// The width open before each tile; the last is after the last tile.
    widths: Vec<f64>,
    width: f64,
    last: f64,
}

impl Default for Gap {
    fn default() -> Self {
        Self::with_width(WIDTH)
    }
}

impl Gap {
    pub fn with_width(width: f64) -> Self {
        Self {
            place: None,
            widths: Vec::new(),
            width,
            last: 0.0,
        }
    }

    pub fn set_width(&mut self, width: f64) {
        self.width = width;
    }

    /// Makes room before tile `place` of `tiles` (`tiles` is after the last
    /// one, and more is the same), or closes it.
    pub fn head(&mut self, place: Option<usize>, tiles: usize, now: f64) {
        if self.done() {
            self.last = now;
        }
        self.place = place.map(|p| p.min(tiles));
        let len = self.widths.len().max(tiles + 1);
        self.widths.resize(len, 0.0);
    }

    /// Room before tile `place` of `tiles`, open at once.
    pub fn open(&mut self, place: usize, tiles: usize, now: f64) {
        self.head(Some(place), tiles, now);
        self.widths.fill(0.0);
        self.widths[place.min(tiles)] = self.width;
    }

    pub fn place(&self) -> Option<usize> {
        self.place
    }

    fn target(&self, i: usize) -> f64 {
        if self.place == Some(i) {
            self.width
        } else {
            0.0
        }
    }

    pub fn step(&mut self, now: f64) {
        let share = 1.0 - (-(now - self.last).max(0.0) / EASE).exp();
        self.last = now;
        for i in 0..self.widths.len() {
            let target = self.target(i);
            let w = &mut self.widths[i];
            *w += (target - *w) * share;
            if (target - *w).abs() < SNAP {
                *w = target;
            }
        }
    }

    pub fn done(&self) -> bool {
        self.widths
            .iter()
            .enumerate()
            .all(|(i, &w)| w == self.target(i))
    }

    pub fn total(&self) -> f64 {
        self.widths.iter().sum()
    }

    /// How far tile `i` moves: the dock grows about its middle.
    pub fn shift(&self, i: usize) -> f64 {
        self.widths.iter().take(i + 1).sum::<f64>() - self.total() / 2.0
    }
}
