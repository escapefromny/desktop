//! Icon files to pixels, bounded: files past a size, compressed SVGs that
//! inflate past it, images past a side, and an SVG's references to other
//! files or compressed SVGs inside it are refused, never loaded.
use std::borrow::Cow;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use image::{ImageReader, Limits, imageops::FilterType};
use resvg::tiny_skia::{self, Pixmap, Transform};
use resvg::usvg;

/// The largest icon file read, and the most a compressed SVG may inflate to.
pub(super) const MAX_FILE: u64 = 32 * 1024 * 1024;
/// How a gzip stream (a `.svgz`) starts.
const GZIP: [u8; 2] = [0x1f, 0x8b];
/// The largest side a raster image (or one inside an SVG) may have.
const MAX_SIDE: u32 = 8192;
/// The most an image may take to decode.
const MAX_ALLOC: u64 = 512 * 1024 * 1024;

/// All of `from` if it is at most `max` bytes, `None` if it is more; at
/// most `max + 1` bytes are ever taken from it.
pub(super) fn at_most(from: impl Read, max: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    from.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= max).then_some(bytes))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    // Looked at before it is opened: opening a FIFO would wait for a writer.
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    at_most(file, MAX_FILE)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("larger than {MAX_FILE} bytes"))
}

fn limits() -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(MAX_SIDE);
    l.max_image_height = Some(MAX_SIDE);
    l.max_alloc = Some(MAX_ALLOC);
    l
}

/// Whether `data` is an image of a side we decode.
fn small_enough(data: &[u8]) -> bool {
    let reader = ImageReader::new(Cursor::new(data)).with_guessed_format();
    let dims = reader.ok().and_then(|r| r.into_dimensions().ok());
    dims.is_some_and(|(w, h)| w <= MAX_SIDE && h <= MAX_SIDE)
}

/// `bytes` inflated if they are gzip (a `.svgz`), to at most `max` bytes:
/// no more than `max + 1` are ever inflated. usvg would inflate them
/// itself, without any bound.
pub(super) fn inflated(bytes: &[u8], max: u64) -> Result<Cow<'_, [u8]>, String> {
    if !bytes.starts_with(&GZIP) {
        return Ok(Cow::Borrowed(bytes));
    }
    let plain = at_most(flate2::read::GzDecoder::new(bytes), max)
        .map_err(|e| format!("broken gzip: {e}"))?
        .ok_or_else(|| format!("inflates to more than {max} bytes"))?;
    // usvg would inflate a second layer, unbounded.
    if plain.starts_with(&GZIP) {
        return Err("gzip inside gzip".into());
    }
    Ok(Cow::Owned(plain))
}

/// SVG options that read no other files and decode no embedded picture
/// larger than an icon may be, nor any compressed SVG (each would inflate
/// on its own: their sum has no bound).
fn svg_options() -> &'static usvg::Options<'static> {
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let data = usvg::ImageHrefResolver::default_data_resolver();
        let resolve_data: usvg::ImageHrefDataResolverFn<'static> =
            Box::new(move |mime, bytes: Arc<Vec<u8>>, o| {
                let raster = !mime.contains("svg");
                let fits = if raster {
                    small_enough(&bytes)
                } else {
                    !bytes.starts_with(&GZIP)
                };
                fits.then(|| data(mime, bytes, o)).flatten()
            });
        usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data,
                resolve_string: Box::new(|_, _| None),
            },
            ..usvg::Options::default()
        }
    })
}

fn is_svg(path: &Path, bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(512)];
    path.extension().is_some_and(|e| e == "svg" || e == "svgz")
        || start.windows(4).any(|w| w == b"<svg")
}

/// The picture at `path`, centred in a `px` square, never stretched.
pub fn raster(path: &Path, px: u32) -> Result<Pixmap, String> {
    let bytes = read(path)?;
    let mut map = Pixmap::new(px, px).ok_or("no room for the picture")?;
    if is_svg(path, &bytes) {
        let plain = inflated(&bytes, MAX_FILE)?;
        // A parse error names what it found (a tag, an entity), from the
        // file and of any length: it is logged, so it is cut.
        let tree = usvg::Tree::from_data(&plain, svg_options())
            .map_err(|e| crate::log::shown(&e.to_string()))?;
        let (w, h) = (tree.size().width(), tree.size().height());
        let s = px as f32 / w.max(h);
        let (dx, dy) = ((px as f32 - w * s) / 2.0, (px as f32 - h * s) / 2.0);
        let t = Transform::from_scale(s, s).post_translate(dx, dy);
        resvg::render(&tree, t, &mut map.as_mut());
        return Ok(map);
    }
    let mut reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    reader.limits(limits());
    let art = reader.decode().map_err(|e| e.to_string())?;
    let art = art.resize(px, px, FilterType::Lanczos3).into_rgba8();
    let (dx, dy) = (
        px.saturating_sub(art.width()) / 2,
        px.saturating_sub(art.height()) / 2,
    );
    let pixels = map.pixels_mut();
    for (x, y, p) in art.enumerate_pixels() {
        let [r, g, b, a] = p.0;
        let i = (y + dy) as usize * px as usize + (x + dx) as usize;
        if let Some(out) = pixels.get_mut(i) {
            *out = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
        }
    }
    Ok(map)
}
