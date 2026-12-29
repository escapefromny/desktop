//! Sizes and colours, and how wide text is.
use std::rc::Rc;

use gpui::{px, Font, TextRun, WindowTextSystem};

pub const CHECK: &str = "check.svg";
pub const DOT: &str = "dot.svg";
pub const NEXT: &str = "next.svg";
pub const UP: &str = "up.svg";
pub const DOWN: &str = "down.svg";
pub const LOCK: &str = "lock.svg";
pub const EYE: &str = "eye.svg";
pub const EYE_OFF: &str = "eye-off.svg";
pub const WIFI: [&str; 3] = ["wifi1.svg", "wifi2.svg", "wifi3.svg"];
/// Marks and arrows are this big.
pub const SIGN: f32 = 12.0;

pub const MENU_SIZE: f32 = 14.5;
pub const KEYS_SIZE: f32 = 13.0;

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
