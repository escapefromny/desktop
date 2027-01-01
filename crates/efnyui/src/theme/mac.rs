//! macOS's look: the colours AppKit has for these things. They are already for
//! light or dark, the accent, and more contrast if that is set.
use gpui::{rgb, Rgba};

use super::color::faded;
use super::Theme;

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
        }
    }
}
