//! What the Settings window is drawn in: the desktop's own colours, from
//! [`efnyui::theme`], by what they are used for here. How much of the text's
//! colour a control or a row has is as in libadwaita's stylesheet.

use efnyui::theme::Theme;
use efnyui::theme::color::{faded, mix};
use gpui::{Hsla, Rgba, rgb, transparent_black};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// What is written is lighter than what it is on.
    pub dark: bool,
    pub window_bg: Hsla,
    pub window_fg: Hsla,
    /// Around the whole window.
    pub window_border: Hsla,
    pub muted_fg: Hsla,
    pub sidebar_bg: Hsla,
    /// The sidebar while another window is in use.
    pub sidebar_away_bg: Hsla,
    pub sidebar_fg: Hsla,
    pub sidebar_border: Hsla,
    pub sidebar_selected: Hsla,
    pub sidebar_hover: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub row_separator: Hsla,
    pub popover_bg: Hsla,
    pub popover_fg: Hsla,
    pub popover_border: Hsla,
    pub popover_hover: Hsla,
    pub accent_bg: Hsla,
    pub accent_fg: Hsla,
    /// A button, an entry, and the like.
    pub control_bg: Hsla,
    pub control_hover: Hsla,
    /// They have none, but for the one that is typed in.
    pub control_border: Hsla,
    /// A switch that is off, and what a slider slides in.
    pub trough: Hsla,
    /// What moves on a switch that is off.
    pub knob_off: Hsla,
    pub destructive_fg: Hsla,
    pub success_fg: Hsla,
    pub warning_fg: Hsla,
}

impl From<Theme> for Palette {
    fn from(theme: Theme) -> Self {
        let app = theme.app;
        let of = |color: Rgba, part: f32| Hsla::from(faded(color, part));
        Self {
            dark: theme.dark(),
            window_bg: app.window.into(),
            window_fg: app.text.into(),
            window_border: of(app.edge, 0.5),
            muted_fg: app.faint.into(),
            sidebar_bg: app.sidebar.into(),
            sidebar_away_bg: app.sidebar_away.into(),
            sidebar_fg: app.sidebar_text.into(),
            sidebar_border: app.sidebar_edge.into(),
            sidebar_selected: of(app.sidebar_text, 0.1),
            sidebar_hover: of(app.sidebar_text, 0.07),
            card_bg: app.card.into(),
            card_border: of(rgb(0), 0.03),
            row_separator: app.card_edge.into(),
            popover_bg: theme.fill.into(),
            popover_fg: theme.text.into(),
            popover_border: theme.edge.into(),
            popover_hover: theme.hover.into(),
            accent_bg: theme.hot.into(),
            accent_fg: theme.on_hot.into(),
            control_bg: of(app.text, 0.1),
            control_hover: of(app.text, 0.15),
            control_border: transparent_black(),
            trough: theme.trough.into(),
            knob_off: mix(app.view, theme.knob, 0.8).into(),
            destructive_fg: app.danger.into(),
            success_fg: app.good.into(),
            warning_fg: app.warn.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use efnyui::theme::{Scheme, System};

    use super::*;

    #[test]
    fn it_is_the_desktops_in_light_and_dark_and_with_any_accent() {
        // Not one of GNOME's nine, which it used to be made into.
        let odd = rgb(0x7F_FF3A);
        for scheme in [Scheme::Light, Scheme::Dark] {
            let theme = Theme::of(&System {
                scheme,
                accent: Some(odd),
                ..System::default()
            });
            let palette = Palette::from(theme);
            assert_eq!(palette.accent_bg, odd.into());
            assert_eq!(palette.window_bg, theme.app.window.into());
            assert_eq!(palette.sidebar_bg, theme.app.sidebar.into());
            assert_eq!(palette.popover_bg, theme.fill.into());
        }
    }
}
