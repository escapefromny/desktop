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
    pub panel_edge: Rgba,
    pub shine: Rgba,
    /// A row of the fan, with the pointer on it, and its edge.
    pub pill: Rgba,
    pub pill_hot: Rgba,
    pub pill_edge: Rgba,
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
        let edge = faded(black, if light { 0.2 } else { 0.5 });
        Glass {
            light,
            dock: theme.fill,
            dock_edge: faded(ink, 0.12),
            dot: faded(ink, 0.85),
            separator: faded(ink, 0.3),
            bubble: faded(theme.fill, 0.9),
            panel: theme.fill,
            panel_edge: edge,
            shine: faded(rgb(0xFF_FFFF), if light { 0.5 } else { 0.14 }),
            pill: faded(theme.fill, 0.8),
            pill_hot: faded(mix(theme.fill, ink, 0.15), 0.92),
            pill_edge: edge,
            text: faded(ink, 0.9),
            sign: faded(ink, 0.75),
            hover: faded(ink, 0.15),
            scrollbar: faded(ink, 0.3),
        }
    }

    /// With the background of the dock at `dock` percent, and of the grid at
    /// `grid`: 100 is solid, and at 0 there is neither it nor its edge.
    pub fn at(self, dock: u32, grid: u32) -> Glass {
        let part = |percent: u32| percent.min(100) as f32 / 100.0;
        let back = |c: Rgba, percent| Rgba {
            a: part(percent),
            ..c
        };
        // All of it from a quarter on, and no jump on the way there.
        let edge = |c: Rgba, percent| faded(c, (part(percent) * 4.0).min(1.0));
        Glass {
            dock: back(self.dock, dock),
            dock_edge: edge(self.dock_edge, dock),
            panel: back(self.panel, grid),
            panel_edge: edge(self.panel_edge, grid),
            shine: edge(self.shine, grid),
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
    fn the_dock_and_the_grid_each_go_by_their_own_opacity() {
        let g = Glass::default();
        let dock = |g: Glass| (g.dock.a, g.dock_edge.a);
        let grid = |g: Glass| (g.panel.a, [g.panel_edge.a, g.shine.a]);
        let edges = [g.panel_edge.a, g.shine.a];
        for (percent, part) in [(25, 0.25), (50, 0.5), (100, 1.0), (900, 1.0)] {
            let (d, p) = (g.at(percent, 0), g.at(0, percent));
            assert_eq!((dock(d), grid(d)), ((part, g.dock_edge.a), (0.0, [0.0; 2])));
            assert_eq!((dock(p), grid(p)), ((0.0, 0.0), (part, edges)));
        }
        // And nothing else does.
        let none = g.at(0, 0);
        let rest = Glass {
            dock: g.dock,
            dock_edge: g.dock_edge,
            panel: g.panel,
            panel_edge: g.panel_edge,
            shine: g.shine,
            ..none
        };
        assert_eq!(rest, g);
    }

    /// What the grid's opacity is until it is set, as the extension's schema has it.
    fn default_opacity() -> u32 {
        let schema = include_str!(
            "../../../../extension/schemas/org.gnome.shell.extensions.escapefromny.gschema.xml"
        );
        let key = schema.split("\"dock-grid-opacity\"").nth(1).unwrap();
        let value = key.split("<default>").nth(1).unwrap();
        value.split('<').next().unwrap().parse().unwrap()
    }

    #[test]
    fn text_can_be_read_on_each_look_over_any_wallpaper() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            for own in [None, Some(Own::Kde(Colors::breeze(scheme)))] {
                let g = Glass::of(&Theme::of(&System {
                    scheme,
                    own,
                    ..System::default()
                }))
                .at(0, default_opacity());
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
