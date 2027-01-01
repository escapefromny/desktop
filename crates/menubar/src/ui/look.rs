//! What the bar is drawn in, as macOS had it up to Sequoia: the desktop's
//! light or dark colour over the wallpaper, which shows through. What is on
//! the bar is light or dark by how bright the two are together.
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
    /// `opacity` is in percent: 0 is only the wallpaper, and 100 hides it.
    /// `behind`: the wallpaper there, if anyone says.
    pub fn new(opacity: u8, behind: Option<Rgba>, theme: &Theme) -> Look {
        let black = rgb(0);
        let part = f32::from(opacity.min(100)) / 100.0;
        let fill = faded(theme.bar, part);
        let ground = mix(behind.unwrap_or(black), theme.bar, part);
        let strong = text_on(ground);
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

    /// On `wallpaper`, on a desktop that is `scheme`.
    fn on(scheme: Scheme, opacity: u8, wallpaper: u32) -> Look {
        Look::new(opacity, Some(rgb(wallpaper)), &theme(scheme))
    }

    #[test]
    fn a_light_desktops_bar_is_light_on_a_dark_wallpaper_too() {
        const NIGHT: u32 = 0x0A_0F1A;
        for opacity in [75, 99, 100] {
            let look = on(Scheme::Light, opacity, NIGHT);
            assert!(look.light, "{opacity}");
            assert_eq!(Rgba { a: 1.0, ..look.fill }, theme(Scheme::Light).bar);
        }
        assert!(!on(Scheme::Dark, 75, WHITE).light);
    }

    #[test]
    fn with_nothing_over_it_the_wallpaper_decides() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            assert_eq!(on(scheme, 0, 0x10_2040).ground, rgb(0x10_2040));
            assert!(!on(scheme, 0, 0x10_2040).light && on(scheme, 0, 0xF0_E8D0).light);
        }
    }

    #[test]
    fn it_goes_from_the_wallpaper_to_solid_without_a_jump() {
        for (scheme, wallpaper) in [(Scheme::Light, 0), (Scheme::Light, WHITE), (Scheme::Dark, 0), (Scheme::Dark, WHITE)] {
            for opacity in 0..100 {
                let (a, b) = (on(scheme, opacity, wallpaper).ground, on(scheme, opacity + 1, wallpaper).ground);
                assert!((a.r - b.r).abs() < 0.011, "{scheme:?} {wallpaper:x} at {opacity}");
            }
            assert_eq!(on(scheme, 100, wallpaper).ground, theme(scheme).bar);
        }
    }

    #[test]
    fn it_can_be_read_on_any_wallpaper() {
        for wallpaper in (0..=0xFF).map(|v| v * 0x01_0101).chain([0xFF_0000, 0x00_FF00, 0x00_00FF, 0xFF_FF00]) {
            for scheme in [Scheme::Light, Scheme::Dark] {
                for opacity in [0, 25, 50, 75, 100] {
                    let l = on(scheme, opacity, wallpaper);
                    assert!(contrast(l.strong, l.ground) >= 3.0 && contrast(l.low, l.ground) >= 4.5, "{scheme:?} {wallpaper:x} at {opacity}");
                }
            }
        }
    }

    #[test]
    fn a_dark_desktops_is_as_it_always_was_without_a_word_of_the_wallpaper() {
        let look = Look::new(50, None, &theme(Scheme::Dark));
        assert_eq!((look.fill, look.strong, look.low), (faded(rgb(0), 0.5), rgb(WHITE), rgba(LOW)));
    }
}
