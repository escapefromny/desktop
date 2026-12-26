//! Tray icons that try the ways apps draw them.
use std::sync::Arc;

use crate::rows::Source;
use crate::tray::picture::{Picture, SIDE};
use crate::tray::TrayItem;

/// All in colour, which the bar takes away: many colours, a sign on a
/// dark tile and on a white one, and one with a red dot that says something is new.
const DRAWINGS: [(&str, &str); 4] = [
    ("Colours", r##"<path fill="#e5484d" d="M16 16V2a14 14 0 0 1 12.1 21z"/><path fill="#30a46c" d="M16 16l12.1 7A14 14 0 0 1 3.9 23z"/><path fill="#ffc53d" d="M16 16L3.9 23A14 14 0 0 1 16 2z"/><circle fill="#fff" cx="16" cy="16" r="7"/><circle fill="#3e63dd" cx="16" cy="16" r="5"/>"##),
    ("Tile", r##"<rect fill="#5b3df5" x="2" y="2" width="28" height="28" rx="7"/><path fill="none" stroke="#fff" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" d="M9 10l6 6-6 6M17 22h7"/>"##),
    ("Light", r##"<rect fill="#fff" x="2" y="2" width="28" height="28" rx="7"/><circle fill="none" stroke="#1f6feb" stroke-width="5" cx="16" cy="16" r="7"/>"##),
    ("New", r##"<path fill="#2b90d9" d="M3 7h26v18H3z"/><path fill="none" stroke="#bfe3ff" stroke-width="2.5" d="M4 9l12 9 12-9"/><circle fill="#ff3b30" cx="25" cy="8" r="6"/>"##),
];

/// The drawings, and a round one with a label.
pub fn tray() -> Vec<TrayItem> {
    let side = i32::try_from(SIDE).unwrap_or(34);
    let round = |colour: [u8; 4]| {
        let middle = side / 2;
        let pixels = (0..side * side).flat_map(|i| {
            let (x, y) = (i % side - middle, i / side - middle);
            if x * x + y * y < (middle - 2) * (middle - 2) { colour } else { [0; 4] }
        });
        Picture::from_pixmaps(&[(side, side, pixels.collect())])
    };
    let item = |title: &str, label: &str, icon: Option<Picture>| {
        TrayItem { title: title.into(), label: label.into(), icon: icon.map(|i| Arc::new(i.grey())), source: Source::Ask("tray".into()) }
    };
    let mut all: Vec<_> = DRAWINGS.iter().map(|(title, art)| {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">{art}</svg>"#);
        item(title, "", Picture::from_svg(svg.as_bytes()))
    }).collect();
    all.push(item("Labelled", "Media", round([255, 240, 160, 60])));
    all
}
