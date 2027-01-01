//! Pictures more than one thing shows.
use gpui::{div, prelude::*, px, svg, Div, Hsla, Rgba};

use crate::style;
use crate::theme::color::faded;

/// A part of a picture in `color` that is there, but not on.
pub fn off(color: Rgba) -> Rgba {
    faded(color, 0.3)
}

/// A mark or an arrow in a menu.
pub fn sign(art: &'static str, color: impl Into<Hsla>) -> impl IntoElement {
    svg().path(art).size(px(style::SIGN)).text_color(color)
}

/// Three waves of Wi-Fi with `strong` of them bright.
pub fn waves(strong: u8, side: f32, color: Rgba) -> Div {
    let waves = style::WIFI.iter().enumerate().map(|(i, wave)| {
        let color = if i < usize::from(strong) { color } else { off(color) };
        svg().absolute().size(px(side)).path(*wave).text_color(color)
    });
    div().relative().size(px(side)).flex_none().children(waves.collect::<Vec<_>>())
}
