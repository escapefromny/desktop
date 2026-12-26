//! The pictures built into the program.
use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

use super::style;

pub struct Assets;

const ART: [(&str, &[u8]); 25] = [
    (style::SKULL, include_bytes!("../../art/efny-skull-symbolic.svg")),
    (style::CHECK, include_bytes!("../../art/check.svg")),
    (style::DOT, include_bytes!("../../art/dot.svg")),
    (style::NEXT, include_bytes!("../../art/next.svg")),
    (style::BACK, include_bytes!("../../art/back.svg")),
    (style::BOLT, include_bytes!("../../art/bolt.svg")),
    (style::BOLT_EDGE, include_bytes!("../../art/bolt-edge.svg")),
    (style::SPEAKER, include_bytes!("../../art/speaker.svg")),
    (style::WAVES[0], include_bytes!("../../art/wave1.svg")),
    (style::WAVES[1], include_bytes!("../../art/wave2.svg")),
    (style::WAVES[2], include_bytes!("../../art/wave3.svg")),
    (style::CROSS, include_bytes!("../../art/cross.svg")),
    (style::WIFI[0], include_bytes!("../../art/wifi1.svg")),
    (style::WIFI[1], include_bytes!("../../art/wifi2.svg")),
    (style::WIFI[2], include_bytes!("../../art/wifi3.svg")),
    (style::SLASH, include_bytes!("../../art/slash.svg")),
    (style::SLASH_EDGE, include_bytes!("../../art/slash-edge.svg")),
    (style::LOCK, include_bytes!("../../art/lock.svg")),
    (style::EYE, include_bytes!("../../art/eye.svg")),
    (style::EYE_OFF, include_bytes!("../../art/eye-off.svg")),
    (style::WIRED, include_bytes!("../../art/wired.svg")),
    (style::RUNE, include_bytes!("../../art/rune.svg")),
    (style::RUNE_UP, include_bytes!("../../art/rune-up.svg")),
    (style::UP, include_bytes!("../../art/up.svg")),
    (style::DOWN, include_bytes!("../../art/down.svg")),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ART.iter().find(|(name, _)| *name == path).map(|(_, art)| Cow::Borrowed(*art)))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ART.iter().map(|(name, _)| (*name).into()).collect())
    }
}
