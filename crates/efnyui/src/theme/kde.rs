//! KDE's look: the colours of the scheme that is set.
use gpui::{rgb, Rgba};

use super::color::{faded, mix};
use super::{Scheme, Surfaces, System, Theme};

/// Those of a scheme's colours that ours are made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub window: Rgba,
    pub text: Rgba,
    pub inactive: Rgba,
    pub link: Rgba,
    /// Where one types.
    pub view: Rgba,
    pub selection: Rgba,
    pub selected: Rgba,
    pub negative: Rgba,
    pub positive: Rgba,
    pub neutral: Rgba,
}

/// Which group of a scheme has them.
pub const WINDOW: &str = "Colors:Window";
pub const VIEW: &str = "Colors:View";
pub const SELECTION: &str = "Colors:Selection";

impl Colors {
    /// Breeze's, from `BreezeLight.colors` and `BreezeDark.colors`.
    pub fn breeze(scheme: Scheme) -> Colors {
        let [window, text, inactive, link, view, selected] = match scheme {
            Scheme::Light => [0xEF_F0F1, 0x23_2629, 0x70_7D8A, 0x29_80B9, 0xFF_FFFF, 0xFF_FFFF],
            Scheme::Dark => [0x20_2326, 0xFC_FCFC, 0xA1_A9B1, 0x1D_99F3, 0x14_1618, 0xFC_FCFC],
        }
        .map(rgb);
        Colors { window, text, inactive, link, view, selection: rgb(0x3D_AEE9), selected, negative: rgb(0xDA_4453), positive: rgb(0x27_AE60), neutral: rgb(0xF6_7400) }
    }

    /// The scheme whose entries `get` gives, by group and key. KDE writes no
    /// colours down until a scheme has been chosen, and goes by Breeze's then
    /// and for any that is missing.
    pub fn read(scheme: Scheme, get: impl Fn(&str, &str) -> Option<String>) -> Colors {
        let breeze = Colors::breeze(scheme);
        let of = |group, key, breeze| get(group, key).and_then(|v| parse(&v)).unwrap_or(breeze);
        Colors {
            window: of(WINDOW, "BackgroundNormal", breeze.window),
            text: of(WINDOW, "ForegroundNormal", breeze.text),
            inactive: of(WINDOW, "ForegroundInactive", breeze.inactive),
            link: of(WINDOW, "ForegroundLink", breeze.link),
            view: of(VIEW, "BackgroundNormal", breeze.view),
            selection: of(SELECTION, "BackgroundNormal", breeze.selection),
            selected: of(SELECTION, "ForegroundNormal", breeze.selected),
            negative: of(VIEW, "ForegroundNegative", breeze.negative),
            positive: of(VIEW, "ForegroundPositive", breeze.positive),
            neutral: of(VIEW, "ForegroundNeutral", breeze.neutral),
        }
    }

    pub(super) fn theme(&self, system: &System) -> Theme {
        let (edge, dim) = if system.contrast { (0.5, 0.6) } else { (0.2, 0.4) };
        let (window, view) = (Rgba { a: 1.0, ..self.window }, Rgba { a: 1.0, ..self.view });
        let line = mix(self.window, self.text, edge);
        Theme {
            // Some schemes have it see-through, which takes a blur behind it.
            bar: window,
            fill: window,
            edge: line,
            text: self.text,
            faint: self.inactive,
            dim: faded(self.text, dim),
            hot: system.accent.unwrap_or(self.selection),
            on_hot: self.selected,
            link: self.link,
            field: self.view,
            hover: faded(self.text, 0.1),
            trough: faded(self.text, 0.2),
            knob: rgb(0xFF_FFFF),
            app: Surfaces {
                window,
                text: self.text,
                faint: self.inactive,
                edge: line,
                view,
                // As in System Settings.
                sidebar: view,
                sidebar_away: view,
                sidebar_text: self.text,
                sidebar_edge: line,
                card: view,
                card_edge: line,
                danger: self.negative,
                good: self.positive,
                warn: self.neutral,
            },
        }
    }
}

/// A colour as KConfig writes it: `61,174,233`, with a fourth number for how
/// opaque it is, or `#3daee9`.
fn parse(value: &str) -> Option<Rgba> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        return (hex.len() == 6).then(|| u32::from_str_radix(hex, 16).ok().map(rgb)).flatten();
    }
    let parts = value.split(',').map(|n| n.trim().parse::<u8>().map(|n| f32::from(n) / 255.0)).collect::<Result<Vec<_>, _>>().ok()?;
    match parts[..] {
        [r, g, b] => Some(Rgba { r, g, b, a: 1.0 }),
        [r, g, b, a] => Some(Rgba { r, g, b, a }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_as_kconfig_writes_them() {
        assert_eq!(parse("61,174,233"), Some(rgb(0x3D_AEE9)));
        assert_eq!(parse(" 61, 174, 233, 255 "), Some(rgb(0x3D_AEE9)));
        assert_eq!(parse("#3daee9"), Some(rgb(0x3D_AEE9)));
        for bad in ["", "61,174", "61,174,256", "1,2,3,4,5", "#3daee", "#é1234", "blue"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_scheme_with_gaps_has_breezes_there() {
        let get = |group: &str, key: &str| match (group, key) {
            (WINDOW, "BackgroundNormal") => Some("253,246,227".into()),
            (SELECTION, "BackgroundNormal") => Some("nonsense".into()),
            _ => None,
        };
        let colors = Colors::read(Scheme::Light, get);
        assert_eq!(colors, Colors { window: rgb(0xFD_F6E3), ..Colors::breeze(Scheme::Light) });
    }
}
