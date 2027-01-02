//! The fan: what is in each slot, its icons turned ahead, and what it
//! paints.
use std::collections::HashMap;
use std::sync::Arc;

use efnyui::theme::color::faded;

use super::glass::Glass;
use super::ops::{Op, Turn};
use super::{ARROW, Target};
use crate::art::Picture;
use crate::art::page::{Label, Page};
use crate::art::text::Line;
use crate::art::turn::turned;
use crate::geometry::fan::*;
use crate::geometry::rect;
use crate::protocol::Screen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Item,
    Control,
    Note,
}

#[derive(Debug)]
pub struct FanBody {
    /// From the dock up; the items come first.
    rows: Vec<(Slot, Line)>,
    tile: (f64, f64),
    shift: f64,
    scale: f64,
    /// Item `i`'s icon turned to millidegrees `a`: whole degrees for the
    /// motion (close enough, and used again on the way back) and its angle
    /// at rest.
    turned: HashMap<(usize, i64), Picture>,
}

fn side(slot: Slot) -> f64 {
    match slot {
        Slot::Item => ICON,
        Slot::Control => BUTTON,
        Slot::Note => 0.0,
    }
}

fn milli(degrees: f64) -> i64 {
    (degrees * 1000.0).round() as i64
}

impl FanBody {
    /// Lays out `page` for the tile centred at `tile` and turns its icons.
    /// Slow: off the UI thread.
    pub fn build(page: &Page, tile: (f64, f64), screen: &Screen) -> FanBody {
        let [left, top, width, _] = screen.work;
        let shown = page.items.len().min(room(tile.1, top));
        let mut rows: Vec<_> = page.items[..shown]
            .iter()
            .map(|i| (Slot::Item, i.label.line.clone()))
            .collect();
        rows.extend(page.note.iter().map(|n| (Slot::Note, Label::fan(n).line)));
        rows.extend(
            page.control(shown)
                .map(|c| (Slot::Control, Label::fan(&c).line)),
        );
        let sides: Vec<f64> = rows.iter().map(|(s, _)| side(*s)).collect();
        let shift = shift(tile.0, &sides, left + width);
        for (i, (_, line)) in rows.iter_mut().enumerate() {
            *line = line.within(pill_max(i, tile.0 + shift, tile.1, left, top) - 2.0 * PILL_PAD);
        }
        let mut turned_icons = HashMap::new();
        let px = ICON * screen.scale;
        for (i, item) in page.items[..shown].iter().enumerate() {
            let Some(icon) = &item.icon else { continue };
            let rest = slot(i, 1.0).2;
            let whole = (0..=rest.round() as i64).map(|d| d as f64);
            for degrees in whole.chain([rest]) {
                if let Some(t) = turned(&icon.image, px, degrees) {
                    turned_icons.insert((i, milli(degrees)), t);
                }
            }
        }
        FanBody {
            rows,
            tile,
            shift,
            scale: screen.scale,
            turned: turned_icons,
        }
    }

    pub fn items(&self) -> usize {
        self.rows.iter().filter(|(s, _)| *s == Slot::Item).count()
    }

    pub fn rows(&self) -> impl Iterator<Item = (Slot, &Line)> {
        self.rows.iter().map(|(s, l)| (*s, l))
    }

    /// The row at `p`: notes cannot be pressed, lower rows are in front.
    pub fn hit(&self, p: (f64, f64)) -> Option<usize> {
        self.rows.iter().enumerate().position(|(i, (kind, line))| {
            let (dx, dy, angle) = slot(i, 1.0);
            let (sin, cos) = angle.to_radians().sin_cos();
            let (x, y) = (p.0 - self.tile.0 - self.shift - dx, p.1 - self.tile.1 - dy);
            let (x, y) = (x * cos + y * sin, y * cos - x * sin);
            let half = side(*kind) / 2.0;
            let high = half.max(PILL / 2.0);
            *kind != Slot::Note
                && x < half
                && x >= -(GAP + line.width + 2.0 * PILL_PAD)
                && y.abs() <= high
        })
    }

    /// The row an arrow key goes to: up is away from the dock.
    pub fn step(&self, from: Option<Target>, key: &str) -> Option<Target> {
        let can = |i: &usize| self.rows.get(*i).is_some_and(|r| r.0 != Slot::Note);
        let n = self.rows.len();
        match (from, key) {
            (Some(Target::Item(i)), "up") => (i + 1..n).find(can),
            (Some(Target::Item(i)), "down") => (0..i.min(n)).rev().find(can),
            (None, "up") => (0..n).find(can),
            (None, "down") => (0..n).rev().find(can),
            _ => None,
        }
        .map(Target::Item)
    }

    /// The icon for item `i` at `degrees`: the one turned nearest.
    fn icon(&self, i: usize, degrees: f64, settled: bool) -> Option<&Picture> {
        let want = if settled { degrees } else { degrees.round() };
        self.turned
            .get(&(i, milli(want)))
            .or_else(|| self.turned.get(&(i, milli(slot(i, 1.0).2))))
    }

    /// The labels, and the icons in front of them, at progress `p`.
    pub fn ops(
        &self,
        p: f64,
        look: Look,
        hot: Option<Target>,
        glass: &Glass,
    ) -> (Vec<Op>, Vec<Op>) {
        let (mut labels, mut icons) = (vec![], vec![]);
        let svg = |ops: &mut Vec<Op>, at, key, svg: Arc<str>, color, turn| {
            ops.push(Op::Svg {
                at,
                key,
                svg,
                color,
                turn,
            })
        };
        for (i, (kind, line)) in self.rows.iter().enumerate().rev() {
            let (dx, dy, angle) = slot(i, p);
            let centre = (self.tile.0 + self.shift * p + dx, self.tile.1 + dy);
            let turn = Turn {
                centre,
                degrees: angle,
                scale: look.label.0,
                pivot: (-GAP, 0.0),
            };
            let hot = hot == Some(Target::Item(i));
            if look.label.1 > 0.0 && look.label.0 > 0.01 {
                let w = line.width + 2.0 * PILL_PAD;
                let at = rect(-GAP - w, -PILL / 2.0, w, PILL);
                let pill = |style: &str| -> Arc<str> {
                    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{PILL}">{style}</svg>"#).into()
                };
                let a = look.label.1.clamp(0.0, 1.0) as f32;
                let full = pill(&format!(
                    r#"<rect width="{w}" height="{PILL}" rx="{PILL_RADIUS}"/>"#
                ));
                svg(
                    &mut labels,
                    at,
                    format!("pill {w}"),
                    full,
                    faded(if hot { glass.pill_hot } else { glass.pill }, a),
                    turn,
                );
                let edge = pill(&format!(
                    r##"<rect x=".5" y=".5" width="{}" height="{}" rx="5" fill="none" stroke="#000"/>"##,
                    w - 1.0,
                    PILL - 1.0
                ));
                svg(
                    &mut labels,
                    at,
                    format!("edge {w}"),
                    edge,
                    faded(glass.pill_edge, a),
                    turn,
                );
                let text = rect(
                    -GAP - w + PILL_PAD,
                    -line.height / 2.0,
                    line.width,
                    line.height,
                );
                svg(
                    &mut labels,
                    text,
                    line.key(),
                    line.svg.clone(),
                    faded(glass.text, a),
                    turn,
                );
            }
            let turn = Turn {
                scale: look.icon.0,
                pivot: (0.0, 0.0),
                ..turn
            };
            match kind {
                Slot::Item => {
                    let Some(image) = self.icon(i, angle, p == 1.0) else {
                        continue;
                    };
                    let n = crate::art::bytes(image).map_or(0.0, |(n, _)| f64::from(n));
                    let d = n / self.scale * look.icon.0;
                    icons.push(Op::Image(
                        rect(centre.0 - d / 2.0, centre.1 - d / 2.0, d, d),
                        image.clone(),
                    ));
                }
                Slot::Control => {
                    let ring = |style: &str| -> Arc<str> {
                        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="58" height="58"><circle cx="29" cy="29" {style}/></svg>"##).into()
                    };
                    let at = rect(-BUTTON / 2.0, -BUTTON / 2.0, BUTTON, BUTTON);
                    let fill = if hot { glass.pill_hot } else { glass.pill };
                    svg(
                        &mut icons,
                        at,
                        "circle".into(),
                        ring(r#"r="29""#),
                        fill,
                        turn,
                    );
                    let stroke = r##"r="28.5" fill="none" stroke="#000""##;
                    svg(
                        &mut icons,
                        at,
                        "ring".into(),
                        ring(stroke),
                        glass.sign,
                        turn,
                    );
                    let g = BUTTON * GLYPH;
                    svg(
                        &mut icons,
                        rect(-g / 2.0, -g / 2.0, g, g),
                        "arrow".into(),
                        ARROW.into(),
                        glass.sign,
                        turn,
                    );
                }
                Slot::Note => {}
            }
        }
        (labels, icons)
    }
}
