//! Points and rectangles in the bar's coordinates: logical pixels from the
//! bar's top left corner. Menus hang below it, in the same coordinates.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn spot(x: f32, y: f32) -> Spot {
    Spot { x, y }
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, p: Spot) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
}

/// Whether going from `from` to `to` heads for the near side of `target`, so
/// that crossing other rows on the way to a flyout does not close it.
pub fn heads_for(from: Spot, to: Spot, target: Rect) -> bool {
    let near = if target.x >= from.x { target.x } else { target.right() };
    let (span, gone) = (near - from.x, to.x - from.x);
    if span == 0.0 || gone == 0.0 || gone.signum() != span.signum() {
        return false;
    }
    // Where the pointer's line meets the flyout's near side.
    let y = from.y + (to.y - from.y) * span / gone;
    y >= target.y && y <= target.bottom()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rect_holds_its_top_left_and_not_its_bottom_right() {
        let r = rect(10.0, 20.0, 30.0, 40.0);
        assert!(r.contains(spot(10.0, 20.0)) && r.contains(spot(39.9, 59.9)));
        assert!(!r.contains(spot(40.0, 30.0)) && !r.contains(spot(20.0, 60.0)) && !r.contains(spot(9.9, 30.0)));
    }

    #[test]
    fn heading_for_a_flyout_on_either_side() {
        let right = rect(100.0, 0.0, 50.0, 200.0);
        assert!(heads_for(spot(10.0, 10.0), spot(15.0, 14.0), right));
        assert!(!heads_for(spot(10.0, 10.0), spot(11.0, 30.0), right), "too steep: it misses below");
        assert!(!heads_for(spot(10.0, 10.0), spot(10.0, 14.0), right), "straight down");
        assert!(!heads_for(spot(10.0, 10.0), spot(5.0, 11.0), right), "away");
        let left = rect(0.0, 0.0, 50.0, 200.0);
        assert!(heads_for(spot(90.0, 10.0), spot(85.0, 14.0), left));
        assert!(!heads_for(spot(90.0, 10.0), spot(95.0, 14.0), left));
    }
}
