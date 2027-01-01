//! Making colours out of others, and whether they can be told apart.
use gpui::{rgb, Rgba};

/// What a graphic has to differ by to be seen on its background, and small
/// text to be read on it (WCAG 2).
const SEEN: f32 = 3.0;
const READ: f32 = 4.5;

/// `c` with only `part` of it there.
pub fn faded(c: impl Into<Rgba>, part: f32) -> Rgba {
    let c = c.into();
    Rgba { a: c.a * part, ..c }
}

/// `from`, `part` of the way to `to`.
pub fn mix(from: Rgba, to: Rgba, part: f32) -> Rgba {
    let way = |a: f32, b: f32| a + (b - a) * part;
    Rgba { r: way(from.r, to.r), g: way(from.g, to.g), b: way(from.b, to.b), a: way(from.a, to.a) }
}

fn luminance(c: Rgba) -> f32 {
    let linear = |v: f32| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// How much two opaque colours differ: from 1, not at all, to 21.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// What to write with on `fill`: white, unless that could not be seen.
pub fn text_on(fill: Rgba) -> Rgba {
    if contrast(rgb(0xFF_FFFF), fill) >= SEEN { rgb(0xFF_FFFF) } else { rgb(0) }
}

/// `c`, as much lighter or darker as it takes to read it on `ground`.
pub fn readable(c: Rgba, ground: Rgba) -> Rgba {
    let (white, black) = (rgb(0xFF_FFFF), rgb(0));
    let end = if contrast(white, ground) > contrast(black, ground) { white } else { black };
    (0u8..=20).map(|i| mix(c, end, f32::from(i) / 20.0)).find(|c| contrast(*c, ground) >= READ).unwrap_or(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_is_as_wcag_has_it() {
        assert!((contrast(rgb(0), rgb(0xFF_FFFF)) - 21.0).abs() < 0.01);
        assert!((contrast(rgb(0x77_7777), rgb(0xFF_FFFF)) - 4.48).abs() < 0.01);
        assert_eq!(contrast(rgb(0x12_3456), rgb(0x12_3456)), 1.0);
    }

    #[test]
    fn white_on_all_of_gnomes_accents_and_black_on_a_bright_one() {
        for accent in [0x35_84E4, 0x21_90A4, 0x3A_944A, 0xC8_8800, 0xED_5B00, 0xE6_2D42, 0xD5_6199, 0x91_41AC, 0x6F_8396] {
            assert_eq!(text_on(rgb(accent)), rgb(0xFF_FFFF), "{accent:x}");
        }
        assert_eq!(text_on(rgb(0xFF_E000)), rgb(0));
    }

    #[test]
    fn readable_leaves_what_is_and_moves_what_is_not() {
        let (dark, light) = (rgb(0x36_363A), rgb(0xFF_FFFF));
        assert_eq!(readable(rgb(0xFF_E000), dark), rgb(0xFF_E000));
        for (c, ground) in [(0x35_84E4, dark), (0xFF_E000, light), (0, dark), (0xFF_FFFF, light)] {
            assert!(contrast(readable(rgb(c), ground), ground) >= READ, "{c:x}");
        }
    }
}
