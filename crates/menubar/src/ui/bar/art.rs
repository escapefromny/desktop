//! The pictures on the bar.
use std::sync::Arc;

use gpui::{div, img, prelude::*, px, rgba, svg, AnyElement, App, RenderImage};
use image::{Frame, RgbaImage};

use crate::bluetooth;
use crate::net::{Sign, Wired};
use crate::power::Battery;
use crate::track::Art;
use crate::tray::picture::{Picture, SIDE};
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
const LOW: u32 = 0xFF45_3AFF;
const EDGE: u32 = 0xFFFF_FF8C;
const FAINT: u32 = 0xFFFF_FF4D;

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

pub fn draw(art: &Art, pictures: &Pictures) -> Option<AnyElement> {
    match art {
        Art::None => None,
        Art::Skull => Some(svg().path(style::SKULL).size(px(ICON)).text_color(gpui::white()).into_any_element()),
        Art::Net(Sign::Wifi(sign)) => Some(wifi(*sign).into_any_element()),
        Art::Net(Sign::Wired(wired)) => Some(cable(*wired).into_any_element()),
        Art::Bluetooth(sign) => Some(rune(*sign).into_any_element()),
        Art::Sound(waves) => Some(speaker(*waves, SOUND).into_any_element()),
        Art::Battery(b) => Some(battery(*b).into_any_element()),
        Art::Logo(p) | Art::Tray(p) => pictures.of(p).map(|i| img(i).size(px(ICON)).flex_none().into_any_element()),
    }
}

/// Tray icons and the user's logo as gpui draws them, made once each: every new one takes room
/// on the graphics card until it is given back.
#[derive(Default)]
pub struct Pictures(Vec<(Arc<Picture>, Arc<RenderImage>)>);

impl Pictures {
    fn of(&self, picture: &Arc<Picture>) -> Option<Arc<RenderImage>> {
        self.0.iter().find(|(p, _)| Arc::ptr_eq(p, picture)).map(|(_, i)| i.clone())
    }

    /// Keeps those `shown`, makes those that are new and gives the rest back.
    pub fn keep<'a>(&mut self, shown: impl Iterator<Item = &'a Arc<Picture>>, cx: &mut App) {
        let mut old = std::mem::take(&mut self.0);
        for picture in shown {
            if let Some(i) = old.iter().position(|(p, _)| Arc::ptr_eq(p, picture)) {
                self.0.push(old.swap_remove(i));
            } else if let Some(pixels) = RgbaImage::from_raw(SIDE, SIDE, picture.0.clone()) {
                self.0.push((picture.clone(), Arc::new(RenderImage::new(vec![Frame::new(pixels)]))));
            }
        }
        for (_, image) in old {
            cx.drop_image(image, None);
        }
    }
}

/// Three waves of Wi-Fi with `strong` of them bright; None: crossed out.
pub fn waves(strong: Option<u8>, side: f32) -> impl IntoElement {
    let layer = |art: &'static str, color| svg().absolute().size(px(side)).path(art).text_color(rgba(color));
    let bright = usize::from(strong.unwrap_or(0));
    let waves = style::WIFI.iter().enumerate().map(|(i, wave)| layer(wave, if i < bright { 0xFFFF_FFFF } else { FAINT }));
    div().relative().size(px(side)).flex_none().children(waves.collect::<Vec<_>>())
        .when(strong.is_none(), |d| d.child(layer(style::SLASH_EDGE, style::BAR_FILL)).child(layer(style::SLASH, 0xFFFF_FFFF)))
}

fn rune(sign: bluetooth::Sign) -> impl IntoElement {
    let layer = |art: &'static str, color| svg().absolute().size(px(RUNE)).path(art).text_color(rgba(color));
    let off = sign == bluetooth::Sign::Off;
    let (art, color) = match sign {
        bluetooth::Sign::Up => (style::RUNE_UP, 0xFFFF_FFFF),
        bluetooth::Sign::On => (style::RUNE, 0xFFFF_FFFF),
        bluetooth::Sign::Off => (style::RUNE, EDGE),
    };
    div().relative().size(px(RUNE)).flex_none().child(layer(art, color))
        .when(off, |d| d.child(layer(style::SLASH_EDGE, style::BAR_FILL)).child(layer(style::SLASH, 0xFFFF_FFFF)))
}

/// Dim unless it leads somewhere, and crossed out when it is unplugged.
fn cable(wired: Wired) -> impl IntoElement {
    let layer = |art: &'static str, color| svg().absolute().size(px(NET)).path(art).text_color(rgba(color));
    let color = if wired == (Wired::Up { internet: true }) { 0xFFFF_FFFF } else { EDGE };
    div().relative().size(px(NET)).flex_none().child(layer(style::WIRED, color))
        .when(wired == Wired::Unplugged, |d| d.child(layer(style::SLASH_EDGE, style::BAR_FILL)).child(layer(style::SLASH, 0xFFFF_FFFF)))
}

fn wifi(sign: wifi::Sign) -> impl IntoElement {
    waves(match sign {
        wifi::Sign::Off => None,
        wifi::Sign::Idle => Some(0),
        // Only its dot, until there is a strength to show.
        wifi::Sign::Joining => Some(1),
        wifi::Sign::Up(strong) => Some(strong),
    }, NET)
}

/// A speaker with `waves` of its three waves, or crossed out.
pub fn speaker(waves: Option<u8>, side: f32) -> impl IntoElement {
    let layer = |art: &'static str, color| svg().absolute().size(px(side)).path(art).text_color(rgba(color));
    let sides = match waves {
        None => vec![layer(style::CROSS, 0xFFFF_FFFF)],
        // The waves it lacks show faintly, so that it keeps its shape.
        Some(n) => style::WAVES.iter().enumerate().map(|(i, wave)| layer(wave, if i < usize::from(n) { 0xFFFF_FFFF } else { FAINT })).collect(),
    };
    div().relative().size(px(side)).flex_none().child(layer(style::SPEAKER, 0xFFFF_FFFF)).children(sides)
}

fn battery(b: Battery) -> impl IntoElement {
    let room = BODY.0 - 2.0 * INSIDE;
    // A sliver shows even when it is all but empty.
    let charge = (room * f32::from(b.percent) / 100.0).max(1.5);
    let fill = if b.low() { rgba(LOW) } else { gpui::white().into() };
    let bolt = |art, color| {
        let (x, y) = ((BODY.0 - BOLT) / 2.0, (BODY.1 - BOLT) / 2.0);
        svg().absolute().left(px(x)).top(px(y)).path(art).size(px(BOLT)).text_color(rgba(color))
    };
    div().flex().items_center().gap(px(1.)).flex_none()
        .child(
            div().relative().w(px(BODY.0)).h(px(BODY.1)).flex_none()
                .child(div().absolute().size_full().rounded(px(4.)).border_1().border_color(rgba(EDGE)))
                .child(
                    div().absolute().left(px(INSIDE)).top(px(INSIDE)).w(px(charge)).h(px(BODY.1 - 2.0 * INSIDE))
                        .rounded(px(2.)).bg(fill),
                )
                // Its dark edge keeps it apart from the charge behind it.
                .when(b.plugged(), |d| d.child(bolt(style::BOLT_EDGE, style::BAR_FILL)).child(bolt(style::BOLT, 0xFFFF_FFFF))),
        )
        .child(div().w(px(BUMP.0)).h(px(BUMP.1)).rounded_r(px(2.)).bg(rgba(EDGE)))
}
