//! A stack's tile as the host describes it: a folder icon, maybe with a
//! glyph on it, or a pile of icons back to front, in a square of side 1000.
use std::borrow::Cow;
use std::path::Path;

use resvg::tiny_skia::{self, FilterQuality, Pixmap, PixmapPaint, Transform};

use super::icons::Icon;
use super::raster::raster;
use super::{picture, straight};
use crate::geometry::fit::Fit;
use crate::log;
use crate::protocol::{Face, Layer};

/// The glyph's colour on the folder: black at 55 % (`STACK_APPS_GLYPH_STYLE`).
const GLYPH_ALPHA: f64 = 0.55;
/// A tile whose folder is missing (`STACK_DIMMED_OPACITY`).
const DIMMED: f64 = 0.45;
/// The most layers of a pile drawn: the last, at the front. The host's
/// pile is its first few items (`STACK_PILE_ITEMS`, 3); each layer is a
/// file read and drawn, so a pile of thousands would hold the reader.
pub const MAX_LAYERS: usize = 16;
/// The most layers drawn behind the front ones (a glyph counts as one: its
/// folder is the front) in all the faces of one `tiles`. Without it,
/// 500 piles of [`MAX_LAYERS`] at scale 8 hold the reader for a minute, and
/// the host kills a program that has not answered a ping for 10 s. Room for
/// 64 of the host's piles of 3, more stacks than a dock has.
pub const MAX_BEHIND: usize = 128;

/// `face` as it is drawn: a pile of more than [`MAX_LAYERS`] layers without
/// those at the back (logged once).
pub fn drawn(face: &Face) -> Cow<'_, Face> {
    match face {
        Face::Pile { layers, dimmed } if layers.len() > MAX_LAYERS => {
            log::once(
                "pile layers",
                format_args!(
                    "a stack's pile of {} layers: the dock draws the last {MAX_LAYERS}",
                    layers.len()
                ),
            );
            Cow::Owned(Face::Pile {
                layers: layers[layers.len() - MAX_LAYERS..].to_vec(),
                dimmed: *dimmed,
            })
        }
        _ => Cow::Borrowed(face),
    }
}

/// `face` with what `left` still allows behind its front layer, taken from
/// `left`: a pile loses its backmost layers and a folder its glyph, never
/// the front (logged once). `left` starts at [`MAX_BEHIND`] for each `tiles`.
pub fn within<'a>(face: Cow<'a, Face>, left: &mut usize) -> Cow<'a, Face> {
    let behind = match &*face {
        Face::Icon { glyph, .. } => usize::from(glyph.is_some()),
        Face::Pile { layers, .. } => layers.len().saturating_sub(1),
    };
    let kept = behind.min(*left);
    *left -= kept;
    if kept == behind {
        return face;
    }
    log::once(
        "layers behind",
        format_args!(
            "the stacks have more than {MAX_BEHIND} layers behind their front ones: \
             the dock draws only the front of the rest"
        ),
    );
    let mut face = face.into_owned();
    match &mut face {
        Face::Icon { glyph, .. } => *glyph = None,
        Face::Pile { layers, .. } => drop(layers.drain(..behind - kept)),
    }
    Cow::Owned(face)
}

fn layer_art(path: &str, side: u32) -> Option<Pixmap> {
    if path.is_empty() {
        return None;
    }
    #[cfg(test)]
    reads::note();
    raster(Path::new(path), side)
        .map_err(|e| {
            log::once(
                path,
                format_args!("could not draw the icon {}: {e}", log::shown(path)),
            )
        })
        .ok()
}

/// Draws `layer` onto `map` (`px` square).
fn put(map: &mut Pixmap, layer: &Layer, px: u32, glyph: bool) {
    let unit = f64::from(px) / 1000.0;
    // A layer may not be larger than twice the tile: a bigger one shows
    // nothing more and would only cost memory.
    let side = (layer.size * unit).round().clamp(1.0, f64::from(px) * 2.0) as u32;
    let Some(mut art) = layer_art(&layer.icon, side) else {
        return;
    };
    if glyph {
        for p in art.pixels_mut() {
            let a = (f64::from(p.alpha()) * GLYPH_ALPHA).round() as u8;
            *p = tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, a).unwrap_or(*p);
        }
    }
    let half = side as f32 / 2.0;
    let (x, y) = ((layer.x * unit) as f32, (layer.y * unit) as f32);
    let t = Transform::from_rotate_at(layer.rotation as f32, half, half).post_translate(x, y);
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    map.draw_pixmap(0, 0, art.as_ref(), &paint, t, None);
}

/// The tile's picture, `px` square, as [`drawn`].
pub fn stack_face(face: &Face, px: u32) -> Option<Icon> {
    let (map, dimmed) = match &*drawn(face) {
        Face::Icon {
            icon,
            glyph,
            dimmed,
        } => {
            let mut map = layer_art(icon, px).or_else(|| Pixmap::new(px, px))?;
            if let Some(g) = glyph {
                put(&mut map, g, px, true);
            }
            (map, *dimmed)
        }
        Face::Pile { layers, dimmed } => {
            let mut map = Pixmap::new(px, px)?;
            layers.iter().for_each(|l| put(&mut map, l, px, false));
            (map, *dimmed)
        }
    };
    let mut img = straight(&map);
    if dimmed {
        img.pixels_mut()
            .for_each(|p| p.0[3] = (f64::from(p.0[3]) * DIMMED).round() as u8);
    }
    Some(Icon {
        dark: None,
        image: picture(img),
        fit: Fit::NONE,
    })
}

/// How many pictures this thread has read to draw faces with.
#[cfg(test)]
pub(crate) mod reads {
    use std::cell::Cell;

    thread_local! {
        static READS: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn note() {
        READS.set(READS.get() + 1);
    }

    /// How many `run` makes.
    pub(crate) fn during(run: impl FnOnce()) -> usize {
        let before = READS.get();
        run();
        READS.get() - before
    }
}
