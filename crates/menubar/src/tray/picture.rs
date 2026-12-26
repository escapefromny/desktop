//! An icon as pixels, from a file or from what an app sends.
use std::path::Path;

use image::{imageops::FilterType, Rgba, Rgba32FImage, RgbaImage};
use resvg::{tiny_skia, usvg};

/// Pixels to a side: twice the size it is drawn at, for a 2x display.
pub const SIDE: u32 = 34;

/// A square of `SIDE`, as gpui wants it: BGRA, not premultiplied.
#[derive(Clone, PartialEq)]
pub struct Picture(pub Vec<u8>);

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Picture")
    }
}

/// Width, height and pixels, each alpha, red, green, blue.
pub type Pixmap = (i32, i32, Vec<u8>);

/// `art` at another size. What is clear in it has a colour too, mostly black,
/// which must not run into the edges of what is not.
fn resize(art: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    // Edges overshoot, and are cut off at 1. That must not happen to some of
    // a pixel's parts and not to others.
    const ROOM: f32 = 0.5;
    let weighed = Rgba32FImage::from_fn(art.width(), art.height(), |x, y| {
        let [r, g, b, a] = art.get_pixel(x, y).0.map(|v| f32::from(v) / 255.0);
        let a = a * ROOM;
        Rgba([r * a, g * a, b * a, a])
    });
    let new = image::imageops::resize(&weighed, w, h, FilterType::Lanczos3);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    RgbaImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = new.get_pixel(x, y).0;
        let alpha = byte(a / ROOM);
        if alpha == 0 { Rgba([0; 4]) } else { Rgba([byte(r / a), byte(g / a), byte(b / a), alpha]) }
    })
}

/// `art` centred in a square, never stretched.
fn square(art: &RgbaImage) -> RgbaImage {
    let side = i64::from(SIDE);
    let (w, h) = (f64::from(art.width()), f64::from(art.height()));
    let scale = f64::from(SIDE) / w.max(h);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let to = |x: f64| ((x * scale).round() as u32).clamp(1, SIDE);
    let art = resize(art, to(w), to(h));
    let mut out = RgbaImage::new(SIDE, SIDE);
    image::imageops::overlay(&mut out, &art, (side - i64::from(art.width())) / 2, (side - i64::from(art.height())) / 2);
    out
}

fn svg(bytes: &[u8]) -> Option<RgbaImage> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let mut map = tiny_skia::Pixmap::new(SIDE, SIDE)?;
    #[allow(clippy::cast_precision_loss)]
    let side = SIDE as f32;
    let (w, h) = (tree.size().width(), tree.size().height());
    let s = side / w.max(h);
    let place = tiny_skia::Transform::from_scale(s, s).post_translate((side - w * s) / 2.0, (side - h * s) / 2.0);
    resvg::render(&tree, place, &mut map.as_mut());
    let straight = map.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    RgbaImage::from_raw(SIDE, SIDE, straight.collect())
}

impl Picture {
    fn from_image(mut art: RgbaImage) -> Picture {
        art.pixels_mut().for_each(|p| p.0.swap(0, 2));
        Picture(art.into_raw())
    }

    pub fn from_svg(bytes: &[u8]) -> Option<Picture> {
        svg(bytes).map(Picture::from_image)
    }

    /// `symbolic`: only its shape counts, and it is drawn white.
    pub fn from_file(path: &Path, symbolic: bool) -> Option<Picture> {
        let bytes = std::fs::read(path).ok()?;
        let start = &bytes[..bytes.len().min(512)];
        let is_svg = path.extension().is_some_and(|e| e == "svg") || start.windows(4).any(|w| w == b"<svg");
        let mut art = if is_svg { svg(&bytes)? } else { square(&image::load_from_memory(&bytes).ok()?.into_rgba8()) };
        if symbolic {
            art.pixels_mut().for_each(|p| p.0 = [255, 255, 255, p.0[3]]);
        }
        Some(Picture::from_image(art))
    }

    /// The best of the sizes an app sent: the smallest that is big enough,
    /// else the biggest.
    pub fn from_pixmaps(maps: &[Pixmap]) -> Option<Picture> {
        let sound = maps.iter().filter_map(|(w, h, data)| {
            let (w, h) = (u32::try_from(*w).ok()?, u32::try_from(*h).ok()?);
            let size = usize::try_from(w).ok()?.checked_mul(usize::try_from(h).ok()?)?.checked_mul(4)?;
            (size > 0 && size == data.len()).then_some((w, h, data))
        });
        let (w, h, data) = sound.min_by_key(|(w, h, _)| {
            let side = *w.max(h);
            if side >= SIDE { (0, side) } else { (1, u32::MAX - side) }
        })?;
        let rgba = data.as_chunks::<4>().0.iter().flat_map(|p| [p[1], p[2], p[3], p[0]]).collect();
        Some(Picture::from_image(square(&RgbaImage::from_raw(w, h, rgba)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn middle(p: &Picture) -> [u8; 4] {
        let i = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
        p.0[i..i + 4].try_into().unwrap()
    }

    fn solid(side: i32, argb: [u8; 4]) -> Pixmap {
        (side, side, argb.repeat((side * side) as usize))
    }

    #[test]
    fn takes_the_best_size_sent() {
        let (red, green, blue) = ([255, 255, 0, 0], [255, 0, 255, 0], [255, 0, 0, 255]);
        let best = |maps: &[Pixmap]| Picture::from_pixmaps(maps).map(|p| middle(&p));
        assert_eq!(best(&[solid(16, red), solid(128, green), solid(48, blue)]), Some([255, 0, 0, 255]), "blue, as BGRA");
        assert_eq!(best(&[solid(16, red), solid(22, green)]), Some([0, 255, 0, 255]));
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn pixmaps_that_lie_about_their_size_are_left_out() {
        let bad = [(10, 10, vec![0; 7]), (-1, 5, vec![]), (0, 0, vec![]), (i32::MAX, i32::MAX, vec![1])];
        assert_eq!(Picture::from_pixmaps(&bad), None);
    }

    #[test]
    fn a_symbolic_icon_is_white_whatever_its_colour() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.svg");
        std::fs::write(&path, r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#102030"/></svg>"##).unwrap();
        assert_eq!(middle(&Picture::from_file(&path, true).unwrap()), [255, 255, 255, 255]);
        assert_eq!(middle(&Picture::from_file(&path, false).unwrap()), [0x30, 0x20, 0x10, 255]);
        assert_eq!(Picture::from_file(&dir.path().join("none.png"), false), None);
        std::fs::write(&path, "not a picture").unwrap();
        assert_eq!(Picture::from_file(&path, false), None);
    }

    #[test]
    fn scaling_does_not_darken_the_edges() {
        let ring = |i: usize| if (i % 8).min(i / 8).min(7 - i % 8).min(7 - i / 8) > 1 { [255, 200, 90, 40] } else { [0; 4] };
        let p = Picture::from_pixmaps(&[(8, 8, (0..64).flat_map(ring).collect())]).unwrap();
        let seen: Vec<_> = p.0.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).collect();
        assert!(seen.iter().any(|p| p[3] < 255), "it has soft edges");
        let odd: Vec<_> = seen.iter().filter(|p| p.iter().zip([40u8, 90, 200]).any(|(a, b)| a.abs_diff(b) > 1)).collect();
        assert!(odd.is_empty(), "of another colour: {odd:?}");
    }

    #[test]
    fn a_wide_icon_is_not_stretched() {
        let p = Picture::from_pixmaps(&[(40, 20, [255, 255, 255, 255].repeat(800))]).unwrap();
        assert_eq!((middle(&p)[3], p.0[3]), (255, 0), "clear above and below");
    }
}
