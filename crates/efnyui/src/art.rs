//! Pictures more than one thing shows.
use gpui::{div, prelude::*, px, rgba, svg, Div};

use crate::style;

/// A picture's part that is there, but not on.
pub const FAINT: u32 = 0xFFFF_FF4D;

/// A mark or an arrow in a menu.
pub fn sign(art: &'static str, color: u32) -> impl IntoElement {
    svg().path(art).size(px(style::SIGN)).text_color(rgba(color))
}

/// Three waves of Wi-Fi with `strong` of them bright.
pub fn waves(strong: u8, side: f32) -> Div {
    let waves = style::WIFI.iter().enumerate().map(|(i, wave)| {
        let color = if i < usize::from(strong) { 0xFFFF_FFFF } else { FAINT };
        svg().absolute().size(px(side)).path(*wave).text_color(rgba(color))
    });
    div().relative().size(px(side)).flex_none().children(waves.collect::<Vec<_>>())
}
