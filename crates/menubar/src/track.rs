//! The bar's titles, tracked as [`efnyui::menu::track`] does.
use std::sync::Arc;

use crate::bluetooth;
use crate::net::Sign;
use crate::power::Battery;
use crate::rows::Act;
use crate::tray::picture::Picture;

pub type Track = efnyui::menu::track::Track<Act>;
pub type Title = efnyui::menu::track::Title<Act>;

/// A title's picture. A tray icon goes before its label, others after.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Art {
    #[default]
    None,
    Skull,
    /// The user's own, in its place.
    Logo(Arc<Picture>),
    Battery(Battery),
    /// The volume's waves, or None if it is muted.
    Sound(Option<u8>),
    Net(Sign),
    Bluetooth(bluetooth::Sign),
    Tray(Arc<Picture>),
}

#[cfg(test)]
mod tests;
