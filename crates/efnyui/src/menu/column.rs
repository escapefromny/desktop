//! One open menu or flyout: where it is and where its rows are.
use crate::geometry::{rect, spot, Rect, Spot};
use super::head::Head;
use super::rows::{Acts, Mark, Row};

pub const ROW: f32 = 26.0;
pub const RULE: f32 = 11.0;
/// Around the rows, border included.
pub const FRAME: f32 = 6.0;
/// From a row's end to its text.
pub const INSET: f32 = 12.0;
/// Before the labels, in a menu with a check or a dot in it.
pub const GUTTER: f32 = 20.0;
/// At least this between a label and its key.
pub const APART: f32 = 32.0;
const NARROWEST: f32 = 160.0;
/// Labels are cut by the width of their letters one by one, which is a bit
/// more than that of the line, where some are moved closer together.
const EASE: f32 = 4.0;
/// A longer label ends in "…": about 50 letters. Keys are never cut.
pub const LONGEST: f32 = 360.0;
/// The arrow at an end of a menu with more rows past it.
pub const ARROW: f32 = 22.0;
/// How far a flyout laps over the menu it came from.
const LAP: f32 = 4.0;

/// Text widths, and the room menus have.
pub struct Metrics {
    pub label: Box<dyn Fn(&str) -> f32>,
    pub keys: Box<dyn Fn(&str) -> f32>,
    pub room: Rect,
}

impl std::fmt::Debug for Metrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Metrics").field("room", &self.room).finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// A title's menu, at the top of the room, with its left side here.
    Under(f32),
    /// A title's menu, at the bottom of the room, over the middle of this.
    Above(Rect),
    /// A flyout of the row at `row` in the menu at `menu`.
    Beside { menu: Rect, row: Rect },
}

#[derive(Clone, Debug)]
pub struct Column<A: Acts> {
    /// Above the rows.
    pub head: Option<A::Head>,
    pub rows: Vec<Row<A>>,
    pub rect: Rect,
    pub gutter: f32,
    /// The highlighted row.
    pub hot: Option<usize>,
    /// The row of the menu before this one that it belongs to.
    pub parent: Option<usize>,
    /// How far down it is scrolled, when it is taller than the room.
    pub scroll: f32,
    tall: f32,
}

fn height<A: Acts>(row: &Row<A>) -> f32 {
    match row {
        Row::Separator => RULE,
        Row::Switch { .. } => 32.0,
        Row::Field(_) => 38.0,
        _ => ROW,
    }
}

/// `at`, moved to be between `low` and `high`.
fn within(at: f32, low: f32, high: f32) -> f32 {
    at.min(high).max(low)
}

impl<A: Acts> Column<A> {
    pub fn new(rows: Vec<Row<A>>, place: Place, parent: Option<usize>, m: &Metrics) -> Self {
        Column::headed(None, rows, place, parent, m)
    }

    pub fn headed(head: Option<A::Head>, rows: Vec<Row<A>>, place: Place, parent: Option<usize>, m: &Metrics) -> Self {
        let (head_w, head_h) = head.as_ref().map_or((0.0, 0.0), Head::size);
        // Networks and devices lose and gain their mark while one looks, and
        // are gone when the switch is off.
        let marked = rows.iter().any(|r| matches!(r, Row::Item { mark, .. } if *mark != Mark::None) || matches!(r, Row::Switch { .. } | Row::Choice { .. } | Row::Network { .. }));
        let gutter = if marked { GUTTER } else { 0.0 };
        let wide = rows.iter().map(|r| {
            EASE + (m.label)(r.label()).min(LONGEST) + match r {
                Row::Item { keys, .. } if !keys.is_empty() => APART + (m.keys)(keys),
                Row::Info { value, .. } => APART + (m.keys)(value),
                Row::Submenu { .. } => APART,
                Row::Switch { .. } => APART + 36.0,
                // Notes come and go, so there is always room for one.
                Row::Choice { .. } => APART + (m.keys)("Couldn’t Connect"),
                Row::Network { .. } => APART + (m.keys)("Wrong Password") + 46.0,
                Row::Field(_) => 260.0,
                _ => 0.0,
            }
        }).fold(0.0, f32::max);
        let w = (wide + gutter + 2.0 * (INSET + FRAME)).ceil().max(head_w + 2.0 * FRAME).max(NARROWEST).min(m.room.w);
        let tall = head_h + rows.iter().map(height).sum::<f32>() + 2.0 * FRAME;
        let h = tall.min(m.room.h);
        let (x, y) = match place {
            Place::Under(x) => (x, m.room.y),
            Place::Above(r) => (r.x + (r.w - w) / 2.0, m.room.bottom() - h),
            Place::Beside { menu, row } => {
                let right = menu.right() - LAP;
                let left = menu.x + LAP - w;
                // On the left only when it does not fit on the right.
                (if right + w > m.room.right() && left >= m.room.x { left } else { right }, row.y - FRAME)
            }
        };
        let (x, y) = (within(x, m.room.x, m.room.right() - w), within(y, m.room.y, m.room.bottom() - h));
        Column { head, rows, rect: rect(x, y, w, h), gutter, hot: None, parent, scroll: 0.0, tall }
    }

    /// At least `w` wide, as far as there is room.
    pub fn widen(&mut self, w: f32, m: &Metrics) {
        self.rect.w = self.rect.w.max(w).min(m.room.w);
        self.rect.x = within(self.rect.x, m.room.x, m.room.right() - self.rect.w);
    }

    /// Whether there are rows out of sight above and below.
    pub fn more(&self) -> (bool, bool) {
        (self.scroll > 0.0, self.scroll < self.tall - self.rect.h)
    }

    /// Which way the arrow at `p` scrolls: -1 up, 1 down, 0 if none is there.
    pub fn arrow_at(&self, p: Spot) -> f32 {
        match (self.rect.contains(p), self.more()) {
            (true, (true, _)) if p.y < self.rect.y + ARROW => -1.0,
            (true, (_, true)) if p.y >= self.rect.bottom() - ARROW => 1.0,
            _ => 0.0,
        }
    }

    /// Where the head is, as scrolled now.
    pub fn head_rect(&self) -> Rect {
        let h = self.head.as_ref().map_or(0.0, |h| h.size().1);
        rect(self.rect.x + FRAME, self.rect.y + FRAME - self.scroll, self.rect.w - 2.0 * FRAME, h)
    }

    /// The head and `p` in its own coordinates, if `p` is on it.
    pub fn head_at(&mut self, p: Spot) -> Option<(&mut A::Head, Spot)> {
        let r = self.head_rect();
        let on = self.rect.contains(p) && self.arrow_at(p) == 0.0 && r.contains(p);
        self.head.as_mut().filter(|_| on).map(|h| (h, spot(p.x - r.x, p.y - r.y)))
    }

    /// The head and `p` in its own coordinates, wherever `p` is.
    pub fn head_from(&mut self, p: Spot) -> Option<(&mut A::Head, Spot)> {
        let r = self.head_rect();
        self.head.as_mut().map(|h| (h, spot(p.x - r.x, p.y - r.y)))
    }

    /// Row `i` as scrolled now.
    pub fn row(&self, i: usize) -> Rect {
        let above: f32 = self.rows[..i].iter().map(height).sum();
        rect(self.rect.x + FRAME, self.head_rect().bottom() + above, self.rect.w - 2.0 * FRAME, height(&self.rows[i]))
    }

    pub fn row_at(&self, p: Spot) -> Option<usize> {
        if !self.rect.contains(p) || self.arrow_at(p) != 0.0 {
            return None;
        }
        (0..self.rows.len()).find(|&i| {
            let r = self.row(i);
            p.y >= r.y && p.y < r.bottom()
        })
    }

    pub fn scroll_by(&mut self, dy: f32) {
        self.scroll = (self.scroll + dy).min(self.tall - self.rect.h).max(0.0);
    }

    /// Scrolls just enough to show row `i`.
    pub fn reveal(&mut self, i: usize) {
        let r = self.row(i);
        // Clear of the arrows. The first and last rows have none by then.
        let clear = if self.tall > self.rect.h { ARROW } else { FRAME };
        let (top, bottom) = (self.rect.y + clear, self.rect.bottom() - clear);
        if r.y < top {
            self.scroll_by(r.y - top);
        } else if r.bottom() > bottom {
            self.scroll_by(r.bottom() - bottom);
        }
    }

    /// The next row that can be chosen, going round at the ends.
    pub fn step(&self, down: bool) -> Option<usize> {
        let n = self.rows.len();
        let from = self.hot.unwrap_or(if down { n.wrapping_sub(1) } else { 0 });
        (1..=n).map(|k| if down { (from.wrapping_add(k)) % n } else { (from + n - k) % n }).find(|&i| self.rows[i].live())
    }
}

#[cfg(test)]
pub mod tests;
