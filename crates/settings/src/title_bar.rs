//! How high the title bar is, and where macOS puts its buttons in it. The
//! buttons of any other desktop are [`efnyui::buttons`].

use gpui::{Pixels, Point, point, px};

pub use efnyui::buttons::{INSET as BUTTONS_INSET, double_click, mouse_is_inside};

/// Title bar / header bar height shared by sidebar and content pane.
pub const HEIGHT: Pixels = px(44.0);

/// Where macOS should place system traffic lights if built on macOS.
const SYSTEM_BUTTON_SIZE: Pixels = px(14.0);

pub fn system_button_position() -> Point<Pixels> {
    point(px(14.0), (HEIGHT - SYSTEM_BUTTON_SIZE) / 2.0)
}
