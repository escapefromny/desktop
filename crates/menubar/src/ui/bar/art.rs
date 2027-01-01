//! The pictures on the bar.
use std::sync::Arc;

use gpui::{div, img, prelude::*, px, svg, AnyElement, App, RenderImage, Rgba};
use image::{Frame, RgbaImage};

use efnyui::art::off;

use crate::bluetooth;
use crate::net::{Sign, Wired};
use crate::power::Battery;
use crate::track::Art;
use crate::tray::picture::{Picture, SIDE};
use crate::ui::look::Look;
use crate::ui::style::{self, ICON};
use crate::wifi;

/// The battery's body, and the bump at its end.
const BODY: (f32, f32) = (25.0, 13.0);
const BUMP: (f32, f32) = (2.0, 5.0);
/// Between its outline and its charge.
const INSIDE: f32 = 2.5;
const BOLT: f32 = 13.0;
const SOUND: f32 = 19.0;
/// Of both the waves and the cable, so nothing moves when one gives way.
const NET: f32 = 20.0;
const RUNE: f32 = 18.0;

pub fn width(art: &Art) -> f32 {
    match art {
        Art::None => 0.0,
        Art::Skull | Art::Logo(_) | Art::Tray(_) => ICON,
        Art::Sound(_) => SOUND,
        Art::Net(_) => NET,
        Art::Bluetooth(_) => RUNE,
        Art::Battery(_) => BODY.0 + 1.0 + BUMP.0,
    }
}

pub fn draw(art: &Art, pictures: &Pictures, look: &Look) -> Option<AnyElement> {
    match art {
        Art::None => None,
        Art::Skull => Some(svg().path(style::SKULL).size(px(ICON)).text_color(look.strong).into_any_element()),
        Art::Net(Sign::Wifi(sign)) => Some(wifi(*sign, look).into_any_element()),
        Art::Net(Sign::Wired(wired)) => Some(cable(*wired, look).into_any_element()),
        Art::Bluetooth(sign) => Some(rune(*sign, look).into_any_element()),
        Art::Sound(waves) => Some(speaker(*waves, SOUND, look.strong).into_any_element()),
        Art::Battery(b) => Some(battery(*b, look).into_any_element()),
        Art::Logo(p) | Art::Tray(p) => pictures.of(p, look.light).map(|i| img(i).size(px(ICON)).flex_none().into_any_element()),
    }
}

/// A picture for a dark bar, and for a light one.
struct Pair {
    dark: Arc<RenderImage>,
    light: Arc<RenderImage>,
}

impl Pair {
    fn of(picture: &Picture) -> Option<Pair> {
        let image = |p: Vec<u8>| Some(Arc::new(RenderImage::new(vec![Frame::new(RgbaImage::from_raw(SIDE, SIDE, p)?)])));
        let dark = image(picture.0.clone())?;
        let light = match on_light(picture) {
            Some(pixels) => image(pixels)?,
            None => dark.clone(),
        };
        Some(Pair { dark, light })
    }
}

/// Pictures are made for a dark bar, so one without a colour is white where
/// it matters. On a light bar it is the other way round. One that has colours
/// keeps them: None.
fn on_light(picture: &Picture) -> Option<Vec<u8>> {
    let mut pixels = picture.0.clone();
    let there = pixels.as_chunks_mut::<4>().0;
    if there.iter().any(|[b, g, r, a]| *a > 0 && (b != g || g != r)) {
        return None;
    }
    there.iter_mut().for_each(|[b, g, r, _]| (*b, *g, *r) = (255 - *b, 255 - *g, 255 - *r));
    Some(pixels)
}

/// Tray icons and the user's logo as gpui draws them, made once each: every new one takes room
/// on the graphics card until it is given back.
#[derive(Default)]
pub struct Pictures(Vec<(Arc<Picture>, Pair)>);

impl Pictures {
    fn of(&self, picture: &Arc<Picture>, light: bool) -> Option<Arc<RenderImage>> {
        let (_, pair) = self.0.iter().find(|(p, _)| Arc::ptr_eq(p, picture))?;
        Some(if light { pair.light.clone() } else { pair.dark.clone() })
    }

    /// Keeps those `shown`, makes those that are new and gives the rest back.
    pub fn keep<'a>(&mut self, shown: impl Iterator<Item = &'a Arc<Picture>>, cx: &mut App) {
        let mut old = std::mem::take(&mut self.0);
        for picture in shown {
            if let Some(i) = old.iter().position(|(p, _)| Arc::ptr_eq(p, picture)) {
                self.0.push(old.swap_remove(i));
            } else if let Some(pair) = Pair::of(picture) {
                self.0.push((picture.clone(), pair));
            }
        }
        for (_, pair) in old {
            if !Arc::ptr_eq(&pair.dark, &pair.light) {
                cx.drop_image(pair.light, None);
            }
            cx.drop_image(pair.dark, None);
        }
    }
}

/// Three waves of Wi-Fi with `strong` of them bright; None: crossed out.
fn waves(strong: Option<u8>, look: &Look) -> impl IntoElement {
    let layer = |art: &'static str, color: Rgba| svg().absolute().size(px(NET)).path(art).text_color(color);
    efnyui::art::waves(strong.unwrap_or(0), NET, look.strong)
        .when(strong.is_none(), |d| d.child(layer(style::SLASH_EDGE, look.ground)).child(layer(style::SLASH, look.strong)))
}

fn rune(sign: bluetooth::Sign, look: &Look) -> impl IntoElement {
    let layer = |art: &'static str, color: Rgba| svg().absolute().size(px(RUNE)).path(art).text_color(color);
    let off = sign == bluetooth::Sign::Off;
    let (art, color) = match sign {
        bluetooth::Sign::Up => (style::RUNE_UP, look.strong),
        bluetooth::Sign::On => (style::RUNE, look.strong),
        bluetooth::Sign::Off => (style::RUNE, look.off),
    };
    div().relative().size(px(RUNE)).flex_none().child(layer(art, color))
        .when(off, |d| d.child(layer(style::SLASH_EDGE, look.ground)).child(layer(style::SLASH, look.strong)))
}

/// Dim unless it leads somewhere, and crossed out when it is unplugged.
fn cable(wired: Wired, look: &Look) -> impl IntoElement {
    let layer = |art: &'static str, color: Rgba| svg().absolute().size(px(NET)).path(art).text_color(color);
    let color = if wired == (Wired::Up { internet: true }) { look.strong } else { look.off };
    div().relative().size(px(NET)).flex_none().child(layer(style::WIRED, color))
        .when(wired == Wired::Unplugged, |d| d.child(layer(style::SLASH_EDGE, look.ground)).child(layer(style::SLASH, look.strong)))
}

fn wifi(sign: wifi::Sign, look: &Look) -> impl IntoElement {
    waves(match sign {
        wifi::Sign::Off => None,
        wifi::Sign::Idle => Some(0),
        // Only its dot, until there is a strength to show.
        wifi::Sign::Joining => Some(1),
        wifi::Sign::Up(strong) => Some(strong),
    }, look)
}

/// A speaker with `waves` of its three waves, or crossed out.
pub fn speaker(waves: Option<u8>, side: f32, color: Rgba) -> impl IntoElement {
    let layer = |art: &'static str, color: Rgba| svg().absolute().size(px(side)).path(art).text_color(color);
    let sides = match waves {
        None => vec![layer(style::CROSS, color)],
        // The waves it lacks show faintly, so that it keeps its shape.
        Some(n) => style::WAVES.iter().enumerate().map(|(i, wave)| layer(wave, if i < usize::from(n) { color } else { off(color) })).collect(),
    };
    div().relative().size(px(side)).flex_none().child(layer(style::SPEAKER, color)).children(sides)
}

fn battery(b: Battery, look: &Look) -> impl IntoElement {
    let room = BODY.0 - 2.0 * INSIDE;
    // A sliver shows even when it is all but empty.
    let charge = (room * f32::from(b.percent) / 100.0).max(1.5);
    let fill = if b.low() { look.low } else { look.strong };
    let bolt = |art, color: Rgba| {
        let (x, y) = ((BODY.0 - BOLT) / 2.0, (BODY.1 - BOLT) / 2.0);
        svg().absolute().left(px(x)).top(px(y)).path(art).size(px(BOLT)).text_color(color)
    };
    div().flex().items_center().gap(px(1.)).flex_none()
        .child(
            div().relative().w(px(BODY.0)).h(px(BODY.1)).flex_none()
                .child(div().absolute().size_full().rounded(px(4.)).border_1().border_color(look.off))
                .child(
                    div().absolute().left(px(INSIDE)).top(px(INSIDE)).w(px(charge)).h(px(BODY.1 - 2.0 * INSIDE))
                        .rounded(px(2.)).bg(fill),
                )
                // Its dark edge keeps it apart from the charge behind it.
                .when(b.plugged(), |d| d.child(bolt(style::BOLT_EDGE, look.ground)).child(bolt(style::BOLT, look.strong))),
        )
        .child(div().w(px(BUMP.0)).h(px(BUMP.1)).rounded_r(px(2.)).bg(look.off))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_picture_without_colours_is_turned_for_a_light_bar() {
        let plain = Picture(vec![255, 255, 255, 200, 60, 60, 60, 255, 9, 200, 0, 0]);
        assert_eq!(on_light(&plain).map(|p| p[..8].to_vec()), Some(vec![0, 0, 0, 200, 195, 195, 195, 255]), "what is clear has no colour");
        assert_eq!(on_light(&Picture(vec![255, 255, 255, 255, 0, 0, 200, 255])), None);
    }
}
