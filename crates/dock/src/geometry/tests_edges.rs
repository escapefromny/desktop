//! The geometry's edges the golden files do not reach: bad input, huge
//! and empty counts, and the motion's turns.
use super::{fan, fit::Fit, gap, grid, magnify, motion};
use image::RgbaImage;

#[test]
fn a_gap_opens_moves_and_shuts() {
    let mut g = gap::Gap::default();
    assert!(g.done() && g.shift(3) == 0.0);
    g.head(Some(1), 5, 1000.0);
    assert!(!g.done());
    g.step(1020.0);
    assert!(g.total() > 5.0 && g.total() < gap::WIDTH);
    g.step(2000.0);
    assert!(g.done());
    let w = gap::WIDTH;
    assert_eq!(
        (g.shift(0), g.shift(1), g.shift(4)),
        (-w / 2.0, w / 2.0, w / 2.0)
    );
    g.head(Some(2), 5, 2000.0);
    g.step(2030.0);
    assert!(g.total() > w * 0.99 && g.total() <= w + 1e-9);
    g.head(None, 5, 2030.0);
    g.step(9000.0);
    assert!(g.done() && g.total() == 0.0);
}

#[test]
fn a_gap_past_the_end_is_at_the_end_and_never_grows_its_list() {
    let mut g = gap::Gap::default();
    g.head(Some(u32::MAX as usize), 3, 0.0);
    g.step(10_000.0);
    assert_eq!(g.total(), gap::WIDTH);
    // After the last tile: every tile moves left by half of it.
    assert_eq!(g.shift(2), -gap::WIDTH / 2.0);
    g.head(Some(usize::MAX), 0, 0.0);
    g.step(20_000.0);
    assert_eq!(g.total(), gap::WIDTH);
    // A time going backwards moves nothing.
    g.head(Some(0), 3, 30_000.0);
    g.step(1.0);
    assert_eq!(g.total(), gap::WIDTH);
}

#[test]
fn a_track_finds_its_tiles_and_nothing_outside() {
    let mut t = magnify::Track::new(&[54.0, 12.0, 54.0]);
    assert_eq!(t.length, 6.0 + 120.0 + 6.0);
    assert_eq!(
        (t.tile_at(5.9), t.tile_at(6.0), t.tile_at(59.9)),
        (None, Some(0), Some(0))
    );
    assert_eq!(
        (t.tile_at(60.0), t.tile_at(72.0), t.tile_at(125.9)),
        (Some(1), Some(2), Some(2))
    );
    assert_eq!(t.tile_at(126.0), None);
    t.compute(33.0, 1.0, magnify::max_scale(128));
    assert_eq!(
        t.tile_at(33.0),
        Some(0),
        "the tile under the pointer stays there"
    );
    let empty = magnify::Track::new(&[]);
    assert_eq!(
        (empty.tiles.len(), empty.length, empty.tile_at(6.0)),
        (0, 12.0, None)
    );
}

#[test]
fn off_never_magnifies() {
    for m in [0, 16, 47, 48] {
        let mut t = magnify::Track::new(&[54.0; 3]);
        t.compute(60.0, 1.0, magnify::max_scale(m));
        assert!(t.tiles.iter().all(|&(_, s)| s == 1.0), "{m}");
        assert_eq!(magnify::overhang(magnify::max_scale(m)), 0.0);
    }
}

#[test]
fn a_ramp_turns_round_without_jumping_and_rests_at_once() {
    let mut r = motion::Ramp::default();
    r.head(1.0, 0.0);
    let before = r.value(30.0);
    r.head(0.0, 30.0);
    assert_eq!(r.value(30.0), before);
    assert!(r.done(60.0) && r.value(60.0) == 0.0);
    r.head(1.0, 100.0);
    r.rest(120.0);
    assert!(r.done(120.0) && r.value(120.0) == 0.0 && r.target() == 0.0);
}

#[test]
fn a_bounce_lands() {
    assert_eq!(motion::bounce_end(None), 9600.0);
    assert_eq!(motion::bounce_end(Some(0.0)), 0.0);
    assert_eq!(motion::bounce_end(Some(700.0)), 1200.0);
    assert_eq!(motion::bounce_end(Some(1e300)), 9600.0);
    assert_eq!(motion::bounce_end(Some(-1.0)), 0.0);
    assert_eq!(motion::hop(-5.0), 0.0);
}

#[test]
fn the_grid_scrolls_only_as_far_as_needed() {
    let l = grid::Layout {
        columns: 2,
        rows: 10,
        viewport: 300.0,
        content: 10.0 * grid::PITCH + 21.5,
        ..Default::default()
    };
    assert_eq!(grid::reveal(&l, 1, 0.0), 0.0);
    assert_eq!(grid::reveal(&l, 6, 0.0), 4.0 * grid::PITCH - 300.0);
    assert_eq!(grid::reveal(&l, 19, 0.0), l.content - 300.0);
    assert_eq!(grid::reveal(&l, 0, 500.0), 0.0);
    assert_eq!(l.scroll_max(), l.content - 300.0);
    let none = grid::Layout::default();
    assert_eq!((grid::reveal(&none, 5, 0.0), none.scroll_max()), (0.0, 0.0));
}

#[test]
fn layouts_of_no_room_and_huge_counts_stay_finite() {
    for cells in [0, 1, 5000, usize::MAX >> 8] {
        for work in [[0.0; 4], [0.0, 0.0, 1e9, 1e9], [-1e6, -1e6, 10.0, 10.0]] {
            let l = grid::layout(cells, true, 500.0, 100.0, work);
            let all = [l.x, l.y, l.width, l.height, l.viewport, l.content];
            assert!(all.iter().all(|v| v.is_finite()), "{cells} {work:?}: {l:?}");
            assert!(l.viewport <= l.content && (cells == 0 || l.columns >= 1));
        }
    }
    for cy in [-1e9, 0.0, 1e9] {
        assert!(fan::room(cy, 0.0) <= fan::MAX_ITEMS);
        assert!(fan::pill_max(0, 0.0, cy, 0.0, 0.0) >= 64.0);
    }
    assert_eq!(fan::shift(100.0, &[], 1000.0), 0.0);
}

#[test]
fn measuring_an_empty_or_faint_icon_leaves_it_as_it_is() {
    assert_eq!(Fit::measure(&RgbaImage::new(0, 0)), Fit::NONE);
    assert_eq!(Fit::measure(&RgbaImage::new(10, 10)), Fit::NONE);
    assert_eq!(Fit::of(0.5, 0.5, 0.5, 0.5), Fit::NONE);
    assert!(Fit::of(f64::NAN, 0.0, 1.0, 1.0).scale.is_finite());
    let (x, y, d) = Fit::NONE.centred(40.0, 40.0, 80.0);
    assert_eq!((x, y, d), (0.0, 0.0, 80.0));
}

#[test]
fn a_narrow_work_area_gets_one_column_never_none() {
    // A column takes PITCH and the panel 2 * PAD_SIDE, inside a margin of
    // 12 on each side.
    let wide = |c: f64| 24.0 + 2.0 * grid::PAD_SIDE + c * grid::PITCH;
    for (width, columns) in [
        (wide(2.0) + 0.5, 2),
        (wide(2.0) - 0.5, 1),
        (wide(1.0) + 0.5, 1),
        (10.0, 1),
    ] {
        let l = grid::layout(20, false, 500.0, 700.0, [0.0, 0.0, width, 800.0]);
        assert_eq!(l.columns, columns, "{width} wide");
    }
}
