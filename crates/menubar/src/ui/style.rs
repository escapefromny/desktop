//! The bar's own sizes, colours and pictures, and those it shares.
pub use efnyui::style::*;

pub const SKULL: &str = "skull.svg";
pub const BACK: &str = "back.svg";
pub const BOLT: &str = "bolt.svg";
pub const BOLT_EDGE: &str = "bolt-edge.svg";
pub const SPEAKER: &str = "speaker.svg";
pub const WAVES: [&str; 3] = ["wave1.svg", "wave2.svg", "wave3.svg"];
pub const CROSS: &str = "cross.svg";
pub const SLASH: &str = "slash.svg";
pub const SLASH_EDGE: &str = "slash-edge.svg";
pub const WIRED: &str = "wired.svg";
pub const RUNE: &str = "rune.svg";
pub const RUNE_UP: &str = "rune-up.svg";
pub const ICON: f32 = 17.0;
/// The bar's height.
pub const BAR: f32 = 32.0;
/// Between the bar and its menus.
pub const DROP: f32 = 2.0;
/// Before the first title, and around each title's text.
pub const START: f32 = 8.0;
pub const PAD: f32 = 10.0;

/// Between a title's label and its picture.
pub const GAP: f32 = 6.0;

pub const TITLE_SIZE: f32 = 16.0;

pub const BAR_FILL: u32 = 0x0000_00FF;
pub const TITLE_HOT: u32 = 0xFFFF_FF33;
pub const TITLE_TEXT: u32 = 0xFFFF_FFE6;

/// How far apart the app name is drawn twice. gpui draws a variable font at
/// its default weight only, and the interface font is one, so it has no bold.
pub const BOLDER: f32 = 0.6;
