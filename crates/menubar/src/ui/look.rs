//! What the bar is drawn in, as macOS had it up to Sequoia. The wallpaper
//! shows through, and how bright that is decides between light and dark,
//! whatever the desktop's own look is. Only a solid bar goes by that.
use gpui::{rgb, rgba, Rgba};

use efnyui::theme::color::{faded, mix, readable, text_on};
use efnyui::theme::Theme;

/// A battery that is all but empty.
const LOW: u32 = 0xFF45_3AFF;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The bar's own colour, over what is behind it.
    pub fill: Rgba,
    /// What the two come to, for what has to look like a gap in a picture.
    pub ground: Rgba,
    /// The bar is light, and what is on it dark.
    pub light: bool,
    /// Pictures, and the app's name.
    pub strong: Rgba,
    pub text: Rgba,
    /// A part of a picture that is off.
    pub off: Rgba,
    /// Behind the title whose menu is open.
    pub hot: Rgba,
    pub low: Rgba,
}

impl Look {
    /// `opacity` is in percent. `behind`: the wallpaper there, if anyone says.
    pub fn new(opacity: u8, behind: Option<Rgba>, theme: &Theme) -> Look {
        let black = rgb(0);
        let (fill, ground, strong) = if opacity >= 100 {
            (theme.bar, theme.bar, text_on(theme.bar))
        } else {
            let behind = behind.unwrap_or(black);
            let strong = text_on(behind);
            // Away from the text, so that more of it is easier to read on.
            let tint = if strong == black { rgb(0xFF_FFFF) } else { black };
            let part = f32::from(opacity) / 100.0;
            (faded(tint, part), mix(behind, tint, part), strong)
        };
        Look {
            fill,
            ground,
            light: strong == black,
            strong,
            text: faded(strong, 0.9),
            off: faded(strong, 0.55),
            hot: faded(strong, 0.2),
            low: readable(rgba(LOW), ground),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use efnyui::theme::color::contrast;
    use efnyui::theme::{Scheme, System};

    const WHITE: u32 = 0xFF_FFFF;

    fn theme(scheme: Scheme) -> Theme {
        Theme::of(&System { scheme, ..System::default() })
    }

    #[test]
    fn the_wallpaper_decides_and_not_the_desktops_look() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            for opacity in [0, 50, 99] {
                let on = |wallpaper| Look::new(opacity, Some(rgb(wallpaper)), &theme(scheme));
                assert!(!on(0x10_2040).light && on(0xF0_E8D0).light, "{scheme:?} at {opacity}");
            }
        }
    }

    #[test]
    fn a_solid_bar_goes_by_the_desktops_look_and_not_the_wallpaper() {
        for wallpaper in [0, WHITE] {
            let on = |scheme| Look::new(100, Some(rgb(wallpaper)), &theme(scheme));
            assert!(on(Scheme::Light).light && !on(Scheme::Dark).light);
            assert_eq!((on(Scheme::Light).fill.a, on(Scheme::Dark).fill), (1.0, rgb(0)));
        }
    }

    #[test]
    fn it_can_be_read_on_any_wallpaper_and_the_better_the_more_of_it_there_is() {
        for wallpaper in (0..=0xFF).map(|v| rgb(v * 0x01_0101)).chain([0xFF_0000, 0x00_FF00, 0x00_00FF, 0xFF_FF00].map(rgb)) {
            let looks = [0, 25, 50, 75, 99].map(|o| Look::new(o, Some(wallpaper), &theme(Scheme::Dark)));
            let reads = looks.map(|l| contrast(l.strong, l.ground));
            assert!(reads[0] >= 3.0, "{wallpaper:?}: {reads:?}");
            assert!(reads.is_sorted(), "{wallpaper:?}: {reads:?}");
            assert!(looks.iter().all(|l| contrast(l.low, l.ground) >= 4.5), "{wallpaper:?}");
        }
    }

    #[test]
    fn without_a_word_of_the_wallpaper_it_is_as_it_always_was() {
        let look = Look::new(50, None, &theme(Scheme::Light));
        assert_eq!((look.fill, look.strong, look.low), (faded(rgb(0), 0.5), rgb(WHITE), rgba(LOW)));
    }
}
