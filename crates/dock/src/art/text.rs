//! Lines of text as pictures, made ahead off the UI thread: an SVG of
//! outlines (the fan turns those as it draws them) or a bitmap (the grid
//! scales those). Names come from the host and may be anything: long,
//! empty, right to left, emoji, characters XML does not allow.
use std::sync::Arc;

use resvg::{tiny_skia, usvg};

use super::fonts;
use super::{Picture, picture, straight};

/// More characters than any label shows; a longer name is cut to its head
/// and tail first, so shortening it costs the same as any other.
pub(crate) const MAX_CHARS: usize = 400;
/// The largest bitmap a line is drawn into, per side.
const MAX_BITMAP: f64 = 4096.0;

/// One line, `width` x `height` logical pixels, its baseline `ascent` down.
#[derive(Clone, Debug)]
pub struct Line {
    pub width: f64,
    pub height: f64,
    pub ascent: f64,
    /// Outlines: drawing it needs no fonts.
    pub svg: Arc<str>,
    pub size: f64,
    pub text: String,
}

/// `text` as XML character data: escaped, and with what XML does not allow
/// (controls, U+FFFE and U+FFFF) as spaces.
pub fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if c.is_control() || c == '\u{FFFE}' || c == '\u{FFFF}' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

type Frame = Option<(f64, f64, f64, f64)>;

fn tree(o: &usvg::Options<'_>, text: &str, size: f64, frame: Frame) -> Option<usvg::Tree> {
    let (w, h, x, y) = frame.unwrap_or((10.0, 10.0, 0.0, 0.0));
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><text xml:space="preserve" x="{x}" y="{y}" font-size="{size}" fill="white">{}</text></svg>"#,
        xml_text(text)
    );
    usvg::Tree::from_str(&svg, o).ok()
}

/// Left, width, ascent and descent of `text` drawn from x 0.
fn measure(o: &usvg::Options<'_>, text: &str, size: f64) -> (f64, f64, f64, f64) {
    let bounds =
        tree(o, text, size, None).and_then(|t| Some(t.root().children().first()?.bounding_box()));
    bounds.map_or((0.0, 0.0, size, size / 4.0), |b| {
        let left = f64::from(b.left()).min(0.0);
        (
            left,
            f64::from(b.right()) - left,
            f64::from(-b.top()),
            f64::from(b.bottom()),
        )
    })
}

/// Cuts `text` to its first and last `MAX_CHARS / 2` characters.
fn bounded(text: &str) -> String {
    let count = text.chars().count();
    if count <= MAX_CHARS {
        return text.to_string();
    }
    let half = MAX_CHARS / 2;
    let head: String = text.chars().take(half).collect();
    let tail: String = text.chars().skip(count - half).collect();
    format!("{head}…{tail}")
}

/// `text` with characters taken out of its middle until it `fits`.
pub fn shorten(text: &str, fits: impl Fn(&str) -> bool) -> String {
    let text = bounded(text);
    if fits(&text) {
        return text;
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |keep: usize| {
        let tail = keep / 2;
        let head: String = chars[..keep - tail].iter().collect();
        let end: String = chars[chars.len() - tail..].iter().collect();
        format!("{}…{}", head.trim_end(), end.trim_start())
    };
    let (mut lo, mut hi) = (0, chars.len().saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(&cut(mid)) {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    cut(lo)
}

/// `text` at `size`, shortened to at most `max` wide.
pub fn line(text: &str, size: f64, max: f64) -> Line {
    line_in(&fonts::options(), text, size, max)
}

/// [`line`] in the fonts `o` has: with none, an empty line one pixel wide.
pub(crate) fn line_in(o: &usvg::Options<'_>, text: &str, size: f64, max: f64) -> Line {
    let text = shorten(text, |t| measure(o, t, size).1 <= max);
    let (left, width, ascent, descent) = measure(o, &text, size);
    let (width, height) = (width.ceil().max(1.0), (ascent + descent).ceil().max(1.0));
    let svg = tree(o, &text, size, Some((width, height, -left, ascent)))
        .map(|t| t.to_string(&usvg::WriteOptions::default()));
    Line {
        width,
        height,
        ascent,
        svg: svg.unwrap_or_default().into(),
        size,
        text,
    }
}

impl Line {
    /// Names this drawing for gpui's cache.
    pub fn key(&self) -> String {
        format!("text {} {}", self.size, self.text)
    }

    /// The same line in at most `max`.
    pub fn within(&self, max: f64) -> Line {
        if self.width <= max.ceil() {
            self.clone()
        } else {
            line(&self.text, self.size, max)
        }
    }

    /// White, at `scale` pixels to one.
    pub fn bitmap(&self, scale: f64) -> Option<Picture> {
        let tree = usvg::Tree::from_str(&self.svg, &usvg::Options::default()).ok()?;
        let side = |v: f64| (v * scale).ceil().clamp(1.0, MAX_BITMAP) as u32;
        let mut map = tiny_skia::Pixmap::new(side(self.width), side(self.height))?;
        let t = tiny_skia::Transform::from_scale(scale as f32, scale as f32);
        resvg::render(&tree, t, &mut map.as_mut());
        Some(picture(straight(&map)))
    }
}
