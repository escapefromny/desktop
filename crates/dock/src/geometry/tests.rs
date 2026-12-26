//! The geometry against the extension's own numbers (`golden/`).
use super::golden::{check, constant, lines};
use super::{fan, fit::Fit, grid, magnify, motion};
use image::{Rgba, RgbaImage};

#[test]
fn the_constants_are_the_extensions() {
    let pairs = [
        ("ICON_SIZE_DEFAULT", magnify::ICON),
        ("ICON_GAP", magnify::GAP),
        ("DOCK_PADDING", magnify::PADDING),
        ("DOCK_EDGE_MARGIN", magnify::EDGE_MARGIN),
        ("SEPARATOR_EXTENT", magnify::SEPARATOR),
        ("SEPARATOR_LENGTH_RATIO", magnify::SEPARATOR_RATIO),
        ("INDICATOR_SIZE", magnify::DOT),
        ("LABEL_OFFSET", magnify::LABEL_OFFSET),
        ("PROFILE_RADIUS_HANN", magnify::RADIUS),
        ("ICON_TEXTURE_SIZE", magnify::TEXTURE),
        ("RAMP_DURATION", motion::RAMP_MS),
        ("BOUNCE_HEIGHT_RATIO", motion::BOUNCE_RATIO),
        ("BOUNCE_PERIOD", motion::BOUNCE_MS),
        ("BOUNCE_MAX_DURATION", motion::BOUNCE_CAP_MS),
        ("STACK_FAN_MAX_ITEMS", fan::MAX_ITEMS as f64),
        ("GRID_MAX_ITEMS", grid::MAX_ITEMS as f64),
        ("FAN_ICON_SIZE", fan::ICON),
        ("FAN_OIF_BUTTON_DIAMETER", fan::BUTTON),
        ("FAN_LABEL_HEIGHT", fan::PILL),
        ("FAN_LABEL_PAD_X", fan::PILL_PAD),
        ("FAN_LABEL_CORNER_RADIUS", fan::PILL_RADIUS),
        ("FAN_LABEL_FONT_SIZE", fan::FONT),
        ("FAN_LABEL_GAP", fan::GAP),
        ("FAN_LABEL_MAX_WIDTH", fan::PILL_MAX),
        ("FAN_DURATION_OPEN", fan::OPEN_MS),
        ("FAN_OIF_GLYPH_SCALE", fan::GLYPH),
        ("GRID_CELL_PITCH", grid::PITCH),
        ("GRID_ICON_SIZE", grid::ICON),
        ("GRID_LABEL_MAX_WIDTH", grid::LABEL_MAX),
        ("GRID_LABEL_FONT_SIZE", grid::LABEL_FONT),
        ("GRID_TITLE_FONT_SIZE", grid::TITLE_FONT),
        ("GRID_PAD_SIDE", grid::PAD_SIDE),
        ("GRID_CORNER_RADIUS", grid::CORNER),
        ("GRID_POINTER_WIDTH", grid::POINTER.0),
        ("GRID_POINTER_HEIGHT", grid::POINTER.1),
        ("GRID_NOTE_HEIGHT", grid::NOTE),
        ("GRID_OPEN_RING", grid::RING),
        ("GRID_BACK_SIZE", grid::BACK),
        ("GRID_HIGHLIGHT_RADIUS", grid::HIGHLIGHT_RADIUS),
        ("GRID_OPEN_DURATION", grid::OPEN_MS),
        ("GRID_CLOSE_DURATION", grid::CLOSE_MS),
    ];
    for (name, ours) in pairs {
        assert_eq!(ours, constant(name), "{name}");
    }
    let magnification = (constant("MAGNIFICATION_MIN"), constant("MAGNIFICATION_MAX"));
    let protocol = (
        f64::from(crate::protocol::MAGNIFICATION_MIN),
        f64::from(crate::protocol::MAGNIFICATION_MAX),
    );
    assert_eq!(magnification, protocol);
}

const TRACKS: [&[f64]; 4] = [
    &[54., 54., 54., 54., 54., 54., 54., 54., 12., 54.],
    &[54.],
    &[12., 54., 54.],
    &[],
];

#[test]
fn the_magnification_is_the_extensions() {
    let mut seen = [0; 3];
    for l in lines(include_str!("../../golden/magnify.txt")) {
        match l.what.as_str() {
            "maxscale" => {
                check(&l, &[magnify::max_scale(l.v[0] as u32)], 0.0);
                seen[0] += 1;
            }
            "overhang" => {
                let m = magnify::max_scale(l.v[0] as u32);
                check(&l, &[magnify::overhang(m)], 1e-9);
                seen[1] += 1;
            }
            "track" => {
                let mut t = magnify::Track::new(TRACKS[l.v[0] as usize]);
                t.compute(l.v[2], l.v[3], magnify::max_scale(l.v[1] as u32));
                let mut got = vec![t.start, t.end];
                got.extend(t.tiles.iter().flat_map(|&(c, s)| [c, s]));
                assert_eq!(got.len(), l.v.len() - 4, "{}", l.text);
                check(&l, &got, 1e-9);
                seen[2] += 1;
            }
            other => panic!("magnify.txt: {other}"),
        }
    }
    assert!(seen[0] >= 8 && seen[1] >= 4 && seen[2] >= 700, "{seen:?}");
}

#[test]
fn the_ramp_and_bounce_are_the_extensions() {
    let (mut ramp, mut seen) = (motion::Ramp::default(), 0);
    for l in lines(include_str!("../../golden/motion.txt")) {
        match l.what.as_str() {
            "ramp head" => ramp.head(l.v[0], l.v[1]),
            "ramp value" => {
                let done = if ramp.done(l.v[0]) { 1.0 } else { 0.0 };
                check(&l, &[ramp.value(l.v[0]), done], 1e-12);
            }
            "bounce end" => {
                let stop = (l.v[0] != -1.0).then_some(l.v[0]);
                check(&l, &[motion::bounce_end(stop)], 0.0);
            }
            "bounce hop" => check(&l, &[motion::hop(l.v[0])], 1e-12),
            other => panic!("motion.txt: {other}"),
        }
        seen += 1;
    }
    assert!(seen > 80);
}

#[test]
fn the_fan_is_the_extensions() {
    let mut seen = 0;
    for l in lines(include_str!("../../golden/fan.txt")) {
        let v = &l.v;
        let (got, slack): (Vec<f64>, f64) = match l.what.as_str() {
            "slot" => {
                let s = fan::slot(v[0] as usize, v[1]);
                (vec![s.0, s.1, s.2], 1e-9)
            }
            "room" => (vec![fan::room(v[0], v[1]) as f64], 0.0),
            "shift" => {
                let sides = vec![fan::ICON; v[1] as usize];
                (vec![fan::shift(v[0], &sides, v[2])], 1e-9)
            }
            "pill" => {
                let p = fan::pill_max(v[0] as usize, v[1], v[2], v[3], v[4]);
                (vec![p], 1e-9)
            }
            // The extension rounds opacities to 1/255.
            "open" => {
                let (p, look) = fan::opening(v[0]);
                (vec![p, look.label.0, look.label.1], 0.5 / 255.0 + 1e-9)
            }
            // A close's label opacity is rounded twice: its open look's, then
            // the fade's.
            "close" => {
                let (p, l) = fan::closing(v[0], v[1], v[2] == 1.0);
                let got = vec![p, l.label.0, l.label.1, l.icon.0, l.icon.1];
                (got, 1.5 / 255.0)
            }
            other => panic!("fan.txt: {other}"),
        };
        check(&l, &got, slack);
        seen += 1;
    }
    assert!(seen > 200, "{seen}");
}

#[test]
fn the_grid_is_the_extensions() {
    let mut seen = 0;
    for l in lines(include_str!("../../golden/grid.txt")) {
        let v = &l.v;
        let (got, slack): (Vec<f64>, f64) = match l.what.as_str() {
            "layout" => {
                let work = [v[4], v[5], v[6], v[7]];
                let g = grid::layout(v[0] as usize, v[1] == 1.0, v[2], v[3], work);
                let got = vec![
                    g.columns as f64,
                    g.rows as f64,
                    g.x,
                    g.y,
                    g.width,
                    g.height,
                    g.note_top,
                    g.cells_left,
                    g.cells_top,
                    g.viewport,
                    g.content,
                ];
                (got, 1e-9)
            }
            "text" => {
                let h = grid::highlight(v[0], v[1]);
                let got = vec![grid::label_top(v[0]), grid::title_top(v[1]), h.0, h.1, h.2];
                (got, 1e-9)
            }
            "open" => {
                let o = grid::opening(v[0]);
                (vec![o.0, o.1], 0.5 / 255.0 + 1e-9)
            }
            "close" => {
                let o = grid::closing(v[0], (v[1], v[2]));
                (vec![o.0, o.1], 0.5 / 255.0 + 1e-9)
            }
            other => panic!("grid.txt: {other}"),
        };
        check(&l, &got, slack);
        seen += 1;
    }
    assert!(seen > 150, "{seen}");
}

/// `w` x `h`, alpha `inside` in [x0, x1) x [y0, y1) and `outside` elsewhere.
fn image(v: &[f64]) -> RgbaImage {
    let [w, h, x0, y0, x1, y1, inside, outside] = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| v[i] as u32);
    RgbaImage::from_fn(w, h, |x, y| {
        let a = if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
            inside
        } else {
            outside
        };
        Rgba([9, 9, 9, a as u8])
    })
}

#[test]
fn normalization_is_the_extensions() {
    let (mut boxes, mut images) = (0, 0);
    for l in lines(include_str!("../../golden/fit.txt")) {
        let fit = match l.what.as_str() {
            "box" => {
                boxes += 1;
                Fit::of(l.v[0], l.v[1], l.v[2], l.v[3])
            }
            "image" => {
                images += 1;
                Fit::measure(&image(&l.v))
            }
            other => panic!("fit.txt: {other}"),
        };
        let (x, y, d) = fit.place(24.0, 48.0, 48.0);
        check(&l, &[x, y, d], 1e-9);
    }
    assert!(boxes >= 8 && images >= 8);
}
