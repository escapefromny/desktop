//! macOS's look: the colours AppKit has for these things. They are already for
//! light or dark, the accent, and more contrast if that is set.
use gpui::{rgb, Rgba};

use super::color::faded;
use super::{Surfaces, Theme};

/// By AppKit's names for them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub window_background: Rgba,
    pub separator: Rgba,
    pub label: Rgba,
    pub secondary_label: Rgba,
    pub tertiary_label: Rgba,
    /// The accent, as dark as it takes to write on it.
    pub selected_content_background: Rgba,
    pub selected_menu_item_text: Rgba,
    pub link: Rgba,
    pub text_background: Rgba,
    pub system_red: Rgba,
    pub system_green: Rgba,
    pub system_orange: Rgba,
}

impl Colors {
    pub(super) fn theme(&self) -> Theme {
        Theme {
            bar: self.window_background,
            fill: self.window_background,
            edge: self.separator,
            text: self.label,
            faint: self.secondary_label,
            dim: self.tertiary_label,
            hot: self.selected_content_background,
            on_hot: self.selected_menu_item_text,
            link: self.link,
            field: self.text_background,
            hover: faded(self.label, 0.1),
            trough: faded(self.label, 0.2),
            knob: rgb(0xFF_FFFF),
            app: Surfaces {
                window: self.window_background,
                text: self.label,
                faint: self.secondary_label,
                edge: self.separator,
                view: self.text_background,
                sidebar: self.window_background,
                sidebar_away: self.window_background,
                sidebar_text: self.label,
                sidebar_edge: self.separator,
                card: faded(self.label, 0.05),
                card_edge: self.separator,
                danger: self.system_red,
                good: self.system_green,
                warn: self.system_orange,
            },
        }
    }
}
