//! Sizes, colours and fonts, and how wide text is in them.
use std::rc::Rc;

use gpui::{px, Font, TextRun, WindowTextSystem};

pub const SKULL: &str = "skull.svg";
pub const CHECK: &str = "check.svg";
pub const DOT: &str = "dot.svg";
pub const NEXT: &str = "next.svg";
pub const BACK: &str = "back.svg";
pub const BOLT: &str = "bolt.svg";
pub const BOLT_EDGE: &str = "bolt-edge.svg";
pub const SPEAKER: &str = "speaker.svg";
pub const WAVES: [&str; 3] = ["wave1.svg", "wave2.svg", "wave3.svg"];
pub const CROSS: &str = "cross.svg";
pub const WIFI: [&str; 3] = ["wifi1.svg", "wifi2.svg", "wifi3.svg"];
pub const SLASH: &str = "slash.svg";
pub const SLASH_EDGE: &str = "slash-edge.svg";
pub const WIRED: &str = "wired.svg";
pub const RUNE: &str = "rune.svg";
pub const RUNE_UP: &str = "rune-up.svg";
pub const LOCK: &str = "lock.svg";
pub const EYE: &str = "eye.svg";
pub const EYE_OFF: &str = "eye-off.svg";
pub const UP: &str = "up.svg";
pub const DOWN: &str = "down.svg";
/// Marks and arrows are this big.
pub const SIGN: f32 = 12.0;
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
pub const MENU_SIZE: f32 = 14.5;
pub const KEYS_SIZE: f32 = 13.0;

pub const BAR_FILL: u32 = 0x0000_00FF;
pub const TITLE_HOT: u32 = 0xFFFF_FF33;
pub const TITLE_TEXT: u32 = 0xFFFF_FFE6;
pub const MENU_FILL: u32 = 0x2828_28F5;
pub const MENU_EDGE: u32 = 0xFFFF_FF26;
pub const HOT: u32 = 0x3584_E4FF;
pub const LINK: u32 = 0x78AE_EDFF;
pub const FIELD: u32 = 0x0000_0059;
pub const SWITCH_ON: u32 = HOT;
pub const SWITCH_OFF: u32 = 0xFFFF_FF40;
pub const SWITCH_HOT: u32 = 0x1A4F_8AFF;
pub const TEXT: u32 = 0xFFFF_FFF2;
pub const DIM: u32 = 0xFFFF_FF59;
pub const FAINT: u32 = 0xFFFF_FF80;

/// How far apart the app name is drawn twice. gpui draws a variable font at
/// its default weight only, and the interface font is one, so it has no bold.
pub const BOLDER: f32 = 0.6;

/// Measures one line of text in `font` at `size`.
pub fn ruler(system: Rc<WindowTextSystem>, font: Font, size: f32) -> Box<dyn Fn(&str) -> f32> {
    Box::new(move |text| {
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: gpui::white(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        // Both are one byte, so the run still covers the text.
        f32::from(system.shape_line(text.replace('\n', " ").into(), px(size), &[run], None).width)
    })
}
