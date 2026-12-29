//! The user's own picture in the skull's place.
use std::path::Path;
use std::sync::Arc;

use crate::log;
use crate::tray::picture::Picture;

/// With one of red, green and blue as bright as this, it can be seen on the
/// bar.
const SEEN: u8 = 140;
/// Less than this part of a picture is a speck.
const SPECK: u32 = 20;

/// The picture at `path`; None, for the skull, if there is none to be had.
pub fn load(path: Option<&Path>) -> Option<Arc<Picture>> {
    let path = path?;
    let picture = Picture::from_file(path, false).map(shown).filter(|p| p.0.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    if picture.is_none() {
        log::line(format_args!("going with the skull: {} is no picture", path.display()));
    }
    picture.map(Arc::new)
}

/// In its own colours, unless it is all so dark that it could not be seen:
/// then only its shape counts, and it is white, as the skull is.
fn shown(mut picture: Picture) -> Picture {
    let pixels = picture.0.as_chunks_mut::<4>().0;
    let (mut all, mut seen) = (0, 0);
    for [b, g, r, a] in pixels.iter() {
        all += u32::from(*a);
        seen += if *b.max(g).max(r) >= SEEN { u32::from(*a) } else { 0 };
    }
    if seen <= all / SPECK {
        pixels.iter_mut().for_each(|p| *p = [255, 255, 255, p[3]]);
    }
    picture
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::picture::SIDE;

    /// The blue, green, red and alpha in the middle of what is shown.
    fn middle(svg: &str) -> Option<[u8; 4]> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logo");
        std::fs::write(&path, svg).unwrap();
        let at = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
        load(Some(&path)).map(|p| p.0[at..at + 4].try_into().unwrap())
    }

    fn square(colour: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="{colour}"/></svg>"#)
    }

    #[test]
    fn keeps_its_colours() {
        assert_eq!(middle(&square("#ff8000")), Some([0, 0x80, 0xff, 255]));
        assert_eq!(middle(&square("#c02020")), Some([0x20, 0x20, 0xc0, 255]));
    }

    #[test]
    fn a_dark_one_is_white() {
        for dark in ["#000", "currentColor", "#102040", "#000080"] {
            assert_eq!(middle(&square(dark)), Some([255; 4]), "{dark}");
        }
    }

    #[test]
    fn a_dark_part_stays_dark_beside_a_light_one() {
        let two = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#fff"/><rect x="4" y="4" width="8" height="8"/></svg>"##;
        assert_eq!(middle(two), Some([0, 0, 0, 255]));
    }

    #[test]
    fn without_a_picture_there_is_the_skull() {
        assert_eq!(load(None), None);
        assert_eq!(load(Some(Path::new("/no/such/logo.png"))), None);
        assert_eq!(middle("not a picture"), None);
        assert_eq!(middle(r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"/>"#), None, "nothing to see or click on");
    }
}
