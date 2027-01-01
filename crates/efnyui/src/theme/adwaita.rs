//! GNOME's look: libadwaita's colours for popovers, from its documentation
//! (`doc/css-variables.md`), with whatever accent is set.
use gpui::{rgb, rgba, Rgba};

use super::color::{faded, readable, text_on};
use super::{Scheme, System, Theme};

/// Its blue.
const ACCENT: u32 = 0x35_84E4;

/// How much is left of the text's colour for borders, for dimmed text and for
/// what is disabled; and the same with more contrast.
const PARTS: [f32; 3] = [0.15, 0.55, 0.5];
const CLEARER: [f32; 3] = [0.5, 0.9, 0.4];

pub fn theme(system: &System) -> Theme {
    // A light bar is as a sidebar is, and a dark one as the shell's panel.
    let (bar, fill, text): (Rgba, Rgba, Rgba) = match system.scheme {
        Scheme::Light => (rgb(0xEB_EBED), rgb(0xFF_FFFF), rgba(0x0000_06CC)),
        Scheme::Dark => (rgb(0), rgb(0x36_363A), rgb(0xFF_FFFF)),
    };
    let [edge, faint, dim] = if system.contrast { CLEARER } else { PARTS };
    let hot = system.accent.unwrap_or_else(|| rgb(ACCENT));
    Theme {
        bar,
        fill,
        edge: faded(text, edge),
        text,
        faint: faded(text, faint),
        dim: faded(text, dim),
        hot,
        on_hot: text_on(hot),
        link: readable(hot, fill),
        field: faded(text, 0.1),
        hover: faded(text, 0.1),
        trough: faded(text, 0.2),
        knob: rgb(0xFF_FFFF),
    }
}
