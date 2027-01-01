//! Pictures made off the UI thread: icons from files, stack faces, the
//! fan's turned icons and the labels' text. Everything here takes what the
//! host sends (paths, names) and never panics on it: a file that is missing,
//! broken or too big is no picture, logged once.

pub mod cache;
pub mod face;
pub mod fonts;
pub mod icons;
pub mod page;
mod raster;
pub mod text;
pub mod turn;
pub mod warm;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use gpui::{RenderImage, Rgba};
use image::{Frame, RgbaImage};
use resvg::tiny_skia::Pixmap;
use smallvec::smallvec;

/// A picture as gpui draws it.
pub type Picture = Arc<RenderImage>;

/// gpui wants BGRA, not premultiplied.
pub fn picture(mut img: RgbaImage) -> Picture {
    img.pixels_mut().for_each(|p| p.0.swap(0, 2));
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

/// `art`'s shape, all of it in `color`.
pub fn inked(art: &RenderImage, color: Rgba) -> Option<Picture> {
    let size = art.size(0);
    let byte = |part: f32| (part * 255.0).round() as u8;
    let (r, g, b) = (byte(color.r), byte(color.g), byte(color.b));
    let pixels = art.as_bytes(0)?.as_chunks::<4>().0;
    let pixels = pixels.iter().flat_map(|p| [b, g, r, p[3]]).collect();
    let img = RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, pixels)?;
    Some(Arc::new(RenderImage::new(smallvec![Frame::new(img)])))
}

/// A premultiplied pixmap as straight RGBA.
pub fn straight(map: &Pixmap) -> RgbaImage {
    let (w, h) = (map.width(), map.height());
    RgbaImage::from_fn(w, h, |x, y| {
        let i = (y as usize) * (w as usize) + x as usize;
        map.pixels().get(i).map_or(image::Rgba([0; 4]), |p| {
            let c = p.demultiply();
            image::Rgba([c.red(), c.green(), c.blue(), c.alpha()])
        })
    })
}

/// The pixels of a picture, as straight BGRA, with its side.
pub fn bytes(p: &RenderImage) -> Option<(u32, &[u8])> {
    let size = p.size(0);
    let (w, h) = (size.width.0, size.height.0);
    let bytes = p.as_bytes(0)?;
    let ok = w > 0 && w == h && bytes.len() == (w as usize) * (h as usize) * 4;
    ok.then_some((w as u32, bytes))
}
