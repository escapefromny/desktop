//! The dock's colours, and those of what opens from it: see-through ones
//! made of the desktop's.
use efnyui::theme::Theme;
use efnyui::theme::color::{faded, mix};
use gpui::{Rgba, rgb};

/// By what they are for. An open stack keeps those it opened with, as its
/// labels are pictures made in them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// It is light, and what is on it dark.
    pub light: bool,
    /// The dock itself.
    pub dock: Rgba,
    pub dock_edge: Rgba,
    /// Under what is running, and between the tiles' two parts.
    pub dot: Rgba,
    pub separator: Rgba,
    /// A tile's name.
    pub bubble: Rgba,
    /// The grid's panel, its edge, and the lighter line inside that.
    pub panel: Rgba,
    pub edge: Rgba,
    pub shine: Rgba,
    /// A row of the fan, and with the pointer on it.
    pub pill: Rgba,
    pub pill_hot: Rgba,
    pub text: Rgba,
    /// Arrows and rings.
    pub sign: Rgba,
    /// Behind what the pointer is on.
    pub hover: Rgba,
    pub scrollbar: Rgba,
}

impl Glass {
    pub fn of(theme: &Theme) -> Glass {
        // As on a menu, but all there: see-through text on see-through glass
        // is hard to read.
        let ink = Rgba {
            a: 1.0,
            ..theme.text
        };
        let black = rgb(0);
        // Black around a light panel is a hard line.
        let light = ink.r + ink.g + ink.b < 1.5;
        Glass {
            light,
            dock: theme.fill,
            dock_edge: faded(ink, 0.12),
            dot: faded(ink, 0.85),
            separator: faded(ink, 0.3),
            bubble: faded(theme.fill, 0.9),
            panel: faded(theme.fill, 0.82),
            edge: faded(black, if light { 0.2 } else { 0.5 }),
            shine: faded(rgb(0xFF_FFFF), if light { 0.5 } else { 0.14 }),
            pill: faded(theme.fill, 0.8),
            pill_hot: faded(mix(theme.fill, ink, 0.15), 0.92),
            text: faded(ink, 0.9),
            sign: faded(ink, 0.75),
            hover: faded(ink, 0.15),
            scrollbar: faded(ink, 0.3),
        }
    }

    /// With the dock's background at `percent`: 100 is solid, and at 0 there
    /// is neither that nor its edge.
    pub fn with_dock(self, percent: u32) -> Glass {
        let part = percent.min(100) as f32 / 100.0;
        let edge = self.dock_edge;
        Glass {
            dock: Rgba {
                a: part,
                ..self.dock
            },
            // All of it from a quarter on, and no jump on the way there.
            dock_edge: Rgba {
                a: edge.a * (part * 4.0).min(1.0),
                ..edge
            },
            ..self
        }
    }
}

impl Default for Glass {
    fn default() -> Glass {
        Glass::of(&Theme::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use efnyui::theme::color::contrast;
    use efnyui::theme::kde::Colors;
    use efnyui::theme::{Own, Scheme, System};

    /// `c` as it looks on `ground`.
    fn over(c: Rgba, ground: Rgba) -> Rgba {
        Rgba {
            a: 1.0,
            ..mix(ground, Rgba { a: 1.0, ..c }, c.a)
        }
    }

    #[test]
    fn only_the_dock_itself_goes_by_its_opacity() {
        let g = Glass::default();
        let (none, half, solid) = (g.with_dock(0), g.with_dock(50), g.with_dock(100));
        assert_eq!((none.dock.a, none.dock_edge.a), (0.0, 0.0));
        assert_eq!((half.dock.a, half.dock_edge), (0.5, g.dock_edge));
        assert_eq!((solid.dock.a, solid.dock_edge), (1.0, g.dock_edge));
        assert_eq!(g.with_dock(900), solid);
        let rest = Glass {
            dock: g.dock,
            dock_edge: g.dock_edge,
            ..none
        };
        assert_eq!(rest, g);
    }

    #[test]
    fn text_can_be_read_on_each_look_over_any_wallpaper() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            for own in [None, Some(Own::Kde(Colors::breeze(scheme)))] {
                let g = Glass::of(&Theme::of(&System {
                    scheme,
                    own,
                    ..System::default()
                }));
                for wallpaper in [0, 0x80_8080, 0xFF_FFFF].map(rgb) {
                    for back in [g.bubble, g.panel, g.pill, g.pill_hot] {
                        let back = over(back, wallpaper);
                        let reads = contrast(over(g.text, back), back);
                        assert!(reads >= 4.5, "{scheme:?} {own:?} {wallpaper:?}: {reads}");
                    }
                }
            }
        }
    }
}
