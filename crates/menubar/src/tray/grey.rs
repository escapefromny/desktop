//! Tray icons without their colours, as the bar's own are.
use super::picture::{Picture, SIDE};

/// Less than this part of an icon is a speck.
const SPECK: u32 = 20;
/// As light as this is white, and darker than that is a sign on it.
const WHITE: u8 = 225;
const SIGN: u8 = 160;

/// The lightness of a pixel, which is blue, green, red and alpha.
fn light(p: &[u8; 4]) -> u32 {
    (u32::from(p[0]) * 114 + u32::from(p[1]) * 587 + u32::from(p[2]) * 299) / 1000
}

fn part(of: u32, whole: u32) -> u8 {
    u8::try_from((of * 255 / whole.max(1)).min(255)).unwrap_or(255)
}

impl Picture {
    /// As light as it can be: what is dark in it would not show on the bar,
    /// and one of a single colour comes out white.
    pub fn grey(mut self) -> Picture {
        let pixels = self.0.as_chunks_mut::<4>().0;
        // How much there is of each lightness. What is clear counts for little.
        let mut much = [0u32; 256];
        for p in pixels.iter() {
            much[light(p) as usize] += u32::from(p[3]);
        }
        // The lightest part is to be white, but not a mere speck.
        let mut above = 0;
        let speck = much.iter().sum::<u32>() / SPECK;
        let white = (1..=255).rev().find(|&l| {
            above += much[l as usize];
            above > speck
        });
        for p in pixels.iter_mut() {
            // All black: only its shape is left to show.
            let grey = white.map_or(255, |white| part(light(p), white));
            *p = [grey, grey, grey, p[3]];
        }
        if light_tile(pixels) {
            only_the_sign(pixels);
        }
        self
    }
}

/// Whether a grey icon is a sign on a white tile, which would be the
/// brightest thing on the bar.
fn light_tile(pixels: &[[u8; 4]]) -> bool {
    let side = SIDE as usize;
    if pixels.len() != side * side {
        return false;
    }
    let solid = |x: usize, y: usize| pixels[y * side + x][3] > 127;
    let there: Vec<(usize, usize)> = (0..side * side).map(|i| (i % side, i / side)).filter(|&(x, y)| solid(x, y)).collect();
    let across = |of: fn(&(usize, usize)) -> usize| {
        let all = || there.iter().map(of);
        all().max().unwrap_or(0) + 1 - all().min().unwrap_or(0)
    };
    let (w, h) = (across(|p| p.0), across(|p| p.1));
    // Square or round, and full.
    if w.max(h) * 4 > w.min(h) * 5 || there.len() * 4 < w * h * 3 {
        return false;
    }
    let grey = |&&(x, y): &&(usize, usize)| pixels[y * side + x][0];
    let edge = |&&(x, y): &&(usize, usize)| {
        x == 0 || y == 0 || x + 1 == side || y + 1 == side || !solid(x - 1, y) || !solid(x + 1, y) || !solid(x, y - 1) || !solid(x, y + 1)
    };
    let rim = there.iter().filter(edge).count();
    let white_rim = there.iter().filter(edge).filter(|p| grey(p) >= WHITE).count();
    let white = there.iter().filter(|p| grey(p) >= WHITE).count();
    let sign = there.iter().filter(|p| grey(p) < SIGN).count();
    white_rim * 10 >= rim * 9 && white * 2 >= there.len() && sign * SPECK as usize > there.len()
}

/// Clears what is white, and makes what is dark white in its place.
fn only_the_sign(pixels: &mut [[u8; 4]]) {
    let mut greys: Vec<u8> = pixels.iter().filter(|p| p[3] > 127).map(|p| p[0]).collect();
    greys.sort_unstable();
    // The darkest is to be solid, but for a speck.
    let dark = greys[greys.len() / SPECK as usize];
    for p in pixels {
        let ink = part(u32::from(255 - p[0]), u32::from(255 - dark));
        *p = [255, 255, 255, part(u32::from(p[3]) * u32::from(ink) / 255, 255)];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Greys an icon with this many pixels of each colour, given as red,
    /// green, blue and alpha, and returns the greys and alphas.
    fn grey<const N: usize>(parts: [(usize, [u8; 4]); N]) -> [(u8, u8); N] {
        let pixels = parts.iter().flat_map(|(n, [r, g, b, a])| [*b, *g, *r, *a].repeat(*n)).collect();
        let out = Picture(pixels).grey().0;
        let mut at = 0;
        parts.map(|(n, _)| {
            let p = &out[at * 4..at * 4 + 4];
            at += n;
            assert!(p[0] == p[1] && p[1] == p[2], "no colour is left");
            (p[0], p[3])
        })
    }

    #[test]
    fn an_icon_of_one_colour_becomes_white() {
        for colour in [[0, 0, 0, 255], [20, 20, 20, 255], [0, 0, 255, 255], [90, 200, 120, 255], [255, 255, 255, 255]] {
            assert_eq!(grey([(100, colour), (100, [0; 4])]).map(|p| p.1), [255, 0]);
            assert_eq!(grey([(100, colour)])[0].0, 255, "{colour:?}");
        }
        assert_eq!(grey([(9, [255, 0, 0, 90])]), [(255, 90)], "as clear as it was");
    }

    #[test]
    fn an_icon_of_many_colours_keeps_its_light_and_dark() {
        let [blue, yellow, black] = grey([(100, [30, 60, 200, 255]), (100, [250, 200, 40, 255]), (100, [0, 0, 0, 255])]).map(|p| p.0);
        assert_eq!((yellow, black), (255, 0));
        assert!((60..120).contains(&blue), "{blue}");
    }

    #[test]
    fn a_speck_does_not_keep_an_icon_dark() {
        assert_eq!(grey([(98, [60, 60, 60, 255]), (2, [255, 255, 255, 255])])[0].0, 255);
        assert_eq!(grey([(80, [60, 60, 60, 255]), (20, [255, 255, 255, 255])])[0].0, 60, "that is no speck");
        assert_eq!(grey([(80, [60, 60, 60, 255]), (900, [255, 255, 255, 0])])[0].0, 255, "nor does what is clear");
        assert_eq!(Picture(vec![0; 16]).grey().0[3], 0);
    }

    /// The grey and alpha at the middle, at the edge of `art` and all over.
    fn drawn(art: &str) -> ([u8; 2], [u8; 2]) {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 34 34">{art}</svg>"#);
        let p = Picture::from_svg(svg.as_bytes()).unwrap().grey().0;
        let at = |x: usize, y: usize| [p[(y * 34 + x) * 4], p[(y * 34 + x) * 4 + 3]];
        (at(17, 17), at(17, 3))
    }

    const TILE: &str = r##"<rect x="1" y="1" width="32" height="32" rx="6" fill="#fff"/>"##;
    const DISC: &str = r##"<circle cx="17" cy="17" r="16" fill="#fff"/>"##;
    const SIGNED: &str = r##"<rect x="11" y="11" width="12" height="12" fill="#1f6feb"/>"##;

    #[test]
    fn of_a_white_tile_only_the_sign_is_left() {
        for tile in [TILE, DISC] {
            let (sign, tile) = drawn(&format!("{tile}{SIGNED}"));
            assert_eq!((sign, tile[1]), ([255, 255], 0));
        }
    }

    #[test]
    fn other_icons_are_left_whole() {
        assert_eq!(drawn(TILE).1, [255, 255], "a tile with nothing on it");
        assert_eq!(drawn(DISC).0, [255, 255]);
        let dark = r##"<rect x="1" y="1" width="32" height="32" fill="#1f6feb"/><rect x="11" y="11" width="12" height="12" fill="#fff"/>"##;
        let (sign, tile) = drawn(dark);
        assert_eq!((sign, tile[1]), ([255, 255], 255), "a white sign on a dark tile");
        let framed = r##"<rect x="1" y="1" width="32" height="32" fill="#fff"/><rect x="4" y="4" width="26" height="26" fill="#1f6feb"/>"##;
        assert_eq!(drawn(framed).1, [255, 255], "mostly dark, with a white edge");
        let wide = r##"<rect x="1" y="1" width="32" height="20" fill="#fff"/><rect x="11" y="6" width="12" height="10" fill="#1f6feb"/>"##;
        assert_eq!(drawn(wide).1, [255, 255], "a letter, say, is not a tile");
    }
}
