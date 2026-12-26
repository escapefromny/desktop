//! gpui cannot turn a colour picture, so the fan's icons are turned here,
//! ahead, off the UI thread.
use image::{Rgba, RgbaImage};

use super::{Picture, bytes, picture};

/// The most pixels a turned picture may have on a side.
const MAX_SIDE: f64 = 2048.0;

/// `src` drawn `side` pixels wide and turned `degrees` clockwise about its
/// centre; `None` for a picture that is not square or not there.
pub fn turned(src: &Picture, side: f64, degrees: f64) -> Option<Picture> {
    let (from, bgra) = bytes(src)?;
    if !(1.0..=MAX_SIDE).contains(&side) || !degrees.is_finite() {
        return None;
    }
    let from = i64::from(from);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let n = (side * (sin.abs() + cos.abs())).ceil() as u32 + 2;
    let ratio = from as f64 / side;
    // Premultiplied, so see-through neighbours add no colour. The source is
    // BGRA, and so is what comes out once `picture` swaps it back.
    let texel = |x: i64, y: i64| -> [f64; 4] {
        if x < 0 || y < 0 || x >= from || y >= from {
            return [0.0; 4];
        }
        let i = ((y * from + x) * 4) as usize;
        let Some(p) = bgra.get(i..i + 4) else {
            return [0.0; 4];
        };
        let a = f64::from(p[3]) / 255.0;
        [
            f64::from(p[2]) * a,
            f64::from(p[1]) * a,
            f64::from(p[0]) * a,
            a,
        ]
    };
    let half = f64::from(n) / 2.0;
    let centre = from as f64 / 2.0 - 0.5;
    let img = RgbaImage::from_fn(n, n, |x, y| {
        let (dx, dy) = (f64::from(x) + 0.5 - half, f64::from(y) + 0.5 - half);
        let u = (dx * cos + dy * sin) * ratio + centre;
        let v = (dy * cos - dx * sin) * ratio + centre;
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let mut c = [0.0; 4];
        let corners = [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ];
        for (dx, dy, w) in corners {
            let t = texel(x0 + dx, y0 + dy);
            (0..4).for_each(|i| c[i] += t[i] * w);
        }
        let a = c[3].max(1e-9);
        let channel = |v: f64| (v / a).round().clamp(0.0, 255.0) as u8;
        let alpha = (c[3] * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgba([channel(c[0]), channel(c[1]), channel(c[2]), alpha])
    });
    Some(picture(img))
}
