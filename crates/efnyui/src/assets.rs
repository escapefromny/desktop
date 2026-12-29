//! The pictures built into the crate. A program that draws any of it gives
//! gpui these, or has its own source look here too.
use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

use crate::style;

pub const ART: [(&str, &[u8]); 11] = [
    (style::CHECK, include_bytes!("../art/check.svg")),
    (style::DOT, include_bytes!("../art/dot.svg")),
    (style::NEXT, include_bytes!("../art/next.svg")),
    (style::UP, include_bytes!("../art/up.svg")),
    (style::DOWN, include_bytes!("../art/down.svg")),
    (style::LOCK, include_bytes!("../art/lock.svg")),
    (style::EYE, include_bytes!("../art/eye.svg")),
    (style::EYE_OFF, include_bytes!("../art/eye-off.svg")),
    (style::WIFI[0], include_bytes!("../art/wifi1.svg")),
    (style::WIFI[1], include_bytes!("../art/wifi2.svg")),
    (style::WIFI[2], include_bytes!("../art/wifi3.svg")),
];

#[derive(Debug)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ART.iter().find(|(name, _)| *name == path).map(|(_, art)| Cow::Borrowed(*art)))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ART.iter().map(|(name, _)| (*name).into()).collect())
    }
}
