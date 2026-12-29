//! The pictures built into the program: its own, and those it shares.
use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

use super::style;

pub struct Assets;

const ART: [(&str, &[u8]); 14] = [
    (style::SKULL, include_bytes!("../../art/efny-skull-symbolic.svg")),
    (style::BACK, include_bytes!("../../art/back.svg")),
    (style::BOLT, include_bytes!("../../art/bolt.svg")),
    (style::BOLT_EDGE, include_bytes!("../../art/bolt-edge.svg")),
    (style::SPEAKER, include_bytes!("../../art/speaker.svg")),
    (style::WAVES[0], include_bytes!("../../art/wave1.svg")),
    (style::WAVES[1], include_bytes!("../../art/wave2.svg")),
    (style::WAVES[2], include_bytes!("../../art/wave3.svg")),
    (style::CROSS, include_bytes!("../../art/cross.svg")),
    (style::SLASH, include_bytes!("../../art/slash.svg")),
    (style::SLASH_EDGE, include_bytes!("../../art/slash-edge.svg")),
    (style::WIRED, include_bytes!("../../art/wired.svg")),
    (style::RUNE, include_bytes!("../../art/rune.svg")),
    (style::RUNE_UP, include_bytes!("../../art/rune-up.svg")),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let own = ART.iter().find(|(name, _)| *name == path);
        own.map_or_else(|| efnyui::assets::Assets.load(path), |(_, art)| Ok(Some(Cow::Borrowed(*art))))
    }

    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ART.iter().chain(&efnyui::assets::ART).map(|(name, _)| (*name).into()).collect())
    }
}
