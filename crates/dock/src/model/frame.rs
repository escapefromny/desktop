//! What the dock window shows at one moment, worked out without gpui's
//! windows: where each icon, dot and separator goes, the background, the
//! hovered name, and the part of the window that takes clicks.
use gpui::{Bounds, Pixels};

use super::dock::Dock;
use super::tile::Kind;
use crate::art::Picture;
use crate::geometry::magnify::{DOT, EDGE_MARGIN, LABEL_OFFSET, PADDING, SEPARATOR_RATIO};
use crate::geometry::motion::{BOUNCE_RATIO, bounce_end, hop};
use crate::geometry::rect;
use crate::protocol::AppState;

/// A name this long is shown cut in its middle: a label is one line.
const LABEL_CHARS: usize = 120;

#[derive(Debug, Default)]
pub struct Frame {
    pub icons: Vec<(Bounds<Pixels>, Picture)>,
    pub separators: Vec<Bounds<Pixels>>,
    pub dots: Vec<Bounds<Pixels>>,
    pub back: Option<Bounds<Pixels>>,
    /// The hovered tile's name, centred at x, its bottom at y.
    pub label: Option<(String, f64, f64)>,
    /// Something moves: draw another frame.
    pub moving: bool,
    /// Where the window takes clicks.
    pub region: Bounds<Pixels>,
}

/// A name as one line: controls as spaces, its middle cut when long.
pub fn label_text(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let count = clean.chars().count();
    if count <= LABEL_CHARS {
        return clean;
    }
    let half = LABEL_CHARS / 2;
    let head: String = clean.chars().take(half).collect();
    let tail: String = clean.chars().skip(count - half).collect();
    format!("{}…{}", head.trim_end(), tail.trim_start())
}

impl Dock {
    /// The frame at `now`; `busy`: a menu or view is open (no label).
    pub fn frame(&mut self, now: f64, busy: bool) -> Frame {
        let m = self.ramp.value(now);
        let max = self.max_scale();
        self.track.compute(self.x, m, max);
        self.bounces
            .retain(|_, b| now - b.0 < bounce_end(b.1.map(|s| s - b.0)));
        self.gap.step(now);
        let mut f = Frame {
            moving: !self.ramp.done(now) || !self.bounces.is_empty() || !self.gap.done(),
            ..Frame::default()
        };
        let (height, left, icon_size, thick) =
            (self.height(), self.left(), self.icon_size(), self.thick());
        // Clicks above the resting dock go to the window behind, until
        // icons grow there.
        let grown = m > 0.0 || self.ramp.target() == 1.0;
        let reach = if grown {
            self.magnified() - icon_size
        } else {
            0.0
        };
        let top = height - EDGE_MARGIN - thick - reach;
        f.region = rect(left, top, self.track.length, height - top);

        let base = height - EDGE_MARGIN - PADDING;
        let dots = self.config.is_some_and(|c| c.show_indicators);
        for (i, (t, &(c, s))) in self.tiles.iter().zip(&self.track.tiles).enumerate() {
            let c = left + c + self.gap.shift(i);
            if t.kind == Kind::Separator {
                let long = icon_size * SEPARATOR_RATIO;
                f.separators
                    .push(rect(c - 0.5, base - (icon_size + long) / 2.0, 1.0, long));
                continue;
            }
            if dots
                && matches!(
                    t.kind,
                    Kind::App {
                        state: AppState::Running,
                        ..
                    }
                )
            {
                f.dots
                    .push(rect(c - DOT / 2.0, base + (PADDING - DOT) / 2.0, DOT, DOT));
            }
            let lift = self
                .bounces
                .get(&t.key)
                .map_or(0.0, |b| hop(now - b.0) * icon_size * BOUNCE_RATIO);
            if let Some(icon) = &t.icon {
                let (x, y, d) = icon.fit.place(c, base - lift, icon_size * s);
                f.icons.push((rect(x, y, d, d), icon.on(self.light)));
            }
        }
        f.back = Some(rect(
            left + self.track.start - self.gap.total() / 2.0,
            height - EDGE_MARGIN - thick,
            self.track.end - self.track.start + self.gap.total(),
            thick,
        ));
        let hot = (self.ramp.target() == 1.0 && !busy)
            .then(|| self.track.tile_at(self.x))
            .flatten();
        f.label = hot.and_then(|i| {
            let t = self
                .tiles
                .get(i)
                .filter(|t| !t.is_separator() && !t.name.is_empty())?;
            let &(c, s) = self.track.tiles.get(i)?;
            Some((
                label_text(&t.name),
                left + c,
                base - icon_size * s - LABEL_OFFSET,
            ))
        });
        f
    }
}
