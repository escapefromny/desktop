//! GNOME's look. Its apps have their colours from libadwaita, which is not
//! the same everywhere: a distribution may have its own in it, and the user's
//! `gtk.css` goes on top. So ours are what the installed one says
//! (`libadwaita.rs`), and only without it those of its documentation.
use gpui::{rgb, rgba, Rgba};

use super::color::{faded, readable, text_on};
use super::{Scheme, Surfaces, System, Theme};

/// The colours to ask libadwaita for: what is ours to call them, and the CSS
/// that has it.
macro_rules! colors {
    ($($(#[$doc:meta])* $name:ident = $css:literal,)*) => {
        /// What libadwaita draws its apps in.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Colors { $($(#[$doc])* pub $name: Rgba,)* }

        #[cfg(any(target_os = "linux", test))]
        impl Colors {
            pub(super) const ASKED: &[(&str, &str)] = &[$((stringify!($name), $css),)*];

            /// None if `get` has none for one of them.
            fn gather(get: impl Fn(&str) -> Option<Rgba>) -> Option<Colors> {
                Some(Colors { $($name: get(stringify!($name))?,)* })
            }
        }
    };
}

colors! {
    window = "var(--window-bg-color)",
    window_text = "var(--window-fg-color)",
    view = "var(--view-bg-color)",
    sidebar = "var(--sidebar-bg-color)",
    /// While its window is not the one in use.
    sidebar_away = "var(--sidebar-backdrop-color)",
    sidebar_text = "var(--sidebar-fg-color)",
    sidebar_edge = "var(--sidebar-border-color, var(--sidebar-shade-color))",
    card = "var(--card-bg-color)",
    card_edge = "var(--card-shade-color)",
    popover = "var(--popover-bg-color)",
    popover_text = "var(--popover-fg-color)",
    /// The accent, to write on and to write with.
    accent = "var(--accent-bg-color)",
    on_accent = "var(--accent-fg-color)",
    accent_text = "var(--accent-color)",
    danger = "var(--destructive-color)",
    good = "var(--success-color)",
    warn = "var(--warning-color)",
    /// How much of the text's colour is in a line, in what is beside the main
    /// text, and in what is disabled: only how opaque these are says anything.
    line = "rgb(0 0 0 / var(--border-opacity))",
    beside = "rgb(0 0 0 / var(--dim-opacity))",
    disabled = "rgb(0 0 0 / var(--disabled-opacity))",
}

/// Its blue.
const ACCENT: u32 = 0x35_84E4;

/// A colour as the program that asks writes it: two digits each for red,
/// green, blue and how opaque it is.
#[cfg(any(target_os = "linux", test))]
fn parse(hex: &str) -> Option<Rgba> {
    (hex.len() == 8).then(|| u32::from_str_radix(hex, 16).ok().map(rgba)).flatten()
}

impl Colors {
    /// What `said` has, a colour to a line. None unless it has all of them.
    #[cfg(any(target_os = "linux", test))]
    pub(super) fn read(said: &str) -> Option<Colors> {
        Colors::gather(|name| said.lines().find_map(|l| parse(l.strip_prefix(name)?.strip_prefix(' ')?)))
    }

    /// Those of libadwaita's documentation (`doc/css-variables.md`).
    pub(super) fn documented(system: &System) -> Colors {
        let accent = system.accent.unwrap_or_else(|| rgb(ACCENT));
        let [line, beside, disabled] = if system.contrast { [0.5, 0.9, 0.4] } else { [0.15, 0.55, 0.5] }.map(|a| Rgba { a, ..rgb(0) });
        let [window, view, sidebar, sidebar_away, popover, danger, good, warn] = match system.scheme {
            Scheme::Light => [0xFA_FAFB, 0xFF_FFFF, 0xEB_EBED, 0xF2_F2F4, 0xFF_FFFF, 0xC3_0000, 0x1B_8553, 0x9C_6E03],
            Scheme::Dark => [0x22_2226, 0x1D_1D20, 0x2E_2E32, 0x28_282C, 0x36_363A, 0xFF_938C, 0x78_E9AB, 0xF8_E45C],
        }
        .map(rgb);
        let [text, card, shade] = match system.scheme {
            Scheme::Light => [0x0000_06CC, 0xFFFF_FFFF, 0x0000_0612],
            Scheme::Dark => [0xFFFF_FFFF, 0xFFFF_FF14, 0x0000_065C],
        }
        .map(rgba);
        Colors {
            window, window_text: text, view, sidebar, sidebar_away, sidebar_text: text, sidebar_edge: shade, card, card_edge: shade,
            popover, popover_text: text, accent, on_accent: text_on(accent), accent_text: readable(accent, popover),
            danger, good, warn, line, beside, disabled,
        }
    }

    /// The parts are those of its stylesheet.
    pub(super) fn theme(&self, system: &System) -> Theme {
        let (text, trough) = (self.popover_text, if system.contrast { 0.3 } else { 0.15 });
        Theme {
            // A light bar is as a sidebar is, and a dark one as the shell's panel.
            bar: if system.scheme == Scheme::Light { Rgba { a: 1.0, ..self.sidebar } } else { rgb(0) },
            fill: Rgba { a: 1.0, ..self.popover },
            edge: faded(text, self.line.a),
            text,
            faint: faded(text, self.beside.a),
            dim: faded(text, self.disabled.a),
            hot: self.accent,
            on_hot: self.on_accent,
            link: self.accent_text,
            field: faded(text, 0.1),
            hover: faded(text, 0.1),
            trough: faded(text, trough),
            knob: rgb(0xFF_FFFF),
            app: Surfaces {
                window: Rgba { a: 1.0, ..self.window },
                text: self.window_text,
                faint: faded(self.window_text, self.beside.a),
                edge: faded(self.window_text, self.line.a),
                view: Rgba { a: 1.0, ..self.view },
                sidebar: self.sidebar,
                sidebar_away: self.sidebar_away,
                sidebar_text: self.sidebar_text,
                sidebar_edge: self.sidebar_edge,
                card: self.card,
                card_edge: self.card_edge,
                danger: self.danger,
                good: self.good,
                warn: self.warn,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a program that asks would print, each a colour of its own.
    fn said() -> String {
        Colors::ASKED.iter().enumerate().map(|(i, (name, _))| format!("{name} 0000{i:02x}80\n")).collect()
    }

    #[test]
    fn each_colour_is_read_by_its_own_name() {
        let colors = Colors::read(&said()).unwrap();
        // `sidebar` is also how others start.
        let at = |name| Colors::ASKED.iter().position(|(n, _)| *n == name).unwrap() as u32;
        assert_eq!(colors.sidebar, rgba(at("sidebar") << 8 | 0x80));
        assert_eq!(colors.sidebar_away, rgba(at("sidebar_away") << 8 | 0x80));
        assert_eq!(colors.disabled, rgba(at("disabled") << 8 | 0x80));
    }

    #[test]
    fn with_one_missing_or_wrong_there_are_none() {
        assert_eq!(Colors::read(""), None);
        for (name, _) in Colors::ASKED {
            let without: String = said().lines().filter(|l| !l.starts_with(&format!("{name} "))).map(|l| format!("{l}\n")).collect();
            assert_eq!(Colors::read(&without), None, "{name}");
        }
        assert_eq!(Colors::read(&said().replace("window 000000", "window 00000g")), None);
    }

    #[test]
    fn what_libadwaita_says_is_used_as_it_is() {
        let colors = Colors::read(&said()).unwrap();
        for scheme in [Scheme::Light, Scheme::Dark] {
            // Not the accent the portal has, which a distribution may draw as another.
            let t = colors.theme(&System { scheme, accent: Some(rgb(0xFF_0000)), ..System::default() });
            assert_eq!((t.hot, t.link, t.text), (colors.accent, colors.accent_text, colors.popover_text));
            assert_eq!(t.fill, Rgba { a: 1.0, ..colors.popover }, "a menu has nothing behind it");
            assert_eq!((t.app.sidebar, t.app.card, t.app.danger), (colors.sidebar, colors.card, colors.danger));
        }
    }
}
