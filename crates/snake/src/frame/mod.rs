//! The menu bar frame (K1): every app gets the same bar,
//!
//!     AppName · File · Edit · View · [the app's own menus] · Window · Help
//!
//! filled from whichever source won for the app. Pure: it takes source
//! menus in the internal model and returns the frame's menus; fetching and
//! the wire format live elsewhere.

mod build;
mod dedupe;
pub(crate) mod homepage;
pub(crate) mod keys;
pub(crate) mod roles;
pub(crate) mod untitled;
pub(crate) mod votes;

#[cfg(test)]
mod tests;

use crate::menu::avail::Availability;
use crate::menu::wire::to_wire;
use crate::menu::{Item, Kind};
use crate::model::MenuItem;

pub(crate) use build::{build, build_traced};

/// The id prefix of the frame's lazily served top-level menus.
pub(crate) const PREFIX: &str = "k:";

/// The one disabled row a frame menu left with no items shows (R2-2).
pub(crate) const NO_ITEMS: &str = "No Items";

/// Whether the app is known to use the GTK keystroke convention (design
/// R2-2), decided by the daemon from how the focus resolved. Snake guesses
/// no keystroke for an app it knows nothing about: for an `Unknown` app
/// the frame has no keystroke baselines (Close Window becomes the shell's
/// `close-window` builtin; Undo, Redo, Cut, Copy, Paste, Select All and
/// Help are left out) and no keystroke fallbacks on the app's items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Convention {
    /// A curated menu, an exported GMenuModel, GTK3 in-tree menus, the
    /// GTK4 harvest, or step 5 with exported GTK actions or an AT-SPI
    /// application. Phase 1's baselines apply.
    #[default]
    Gtk,
    /// An exported dbusmenu, or step 5 with none of those signals.
    Unknown,
}

/// What the frame is built from.
#[derive(Clone, Debug, Default)]
pub(crate) struct FrameInput {
    pub(crate) app_name: String,
    /// The source's top-level menus (submenu items with their children).
    pub(crate) menus: Vec<Item>,
    /// Menus the generic layout table (L1) placed, each labelled with the
    /// English name of its role. They merge into that role's frame menu
    /// after the app's own menus, and never count when the app's menus'
    /// roles are detected (L1-1).
    pub(crate) layout: Vec<Item>,
    /// The app's homepage, from its AppStream metainfo, when known.
    pub(crate) homepage: Option<String>,
    /// Whether keystroke baselines and fallbacks apply. The daemon always
    /// sets it; the default (`Gtk`) is phase 1's frame.
    pub(crate) convention: Convention,
}

/// One top-level menu of the frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FrameMenu {
    /// "app", "file", "edit", "view", "other:<n>", "window" or "help".
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) menus: Vec<FrameMenu>,
}

impl Frame {
    pub(crate) fn keys(&self) -> Vec<&str> {
        self.menus.iter().map(|m| m.key.as_str()).collect()
    }

    /// The frame menu a `k:<key>` submenu id names.
    pub(crate) fn menu(&self, submenu_id: &str) -> Option<&FrameMenu> {
        let key = submenu_id.strip_prefix(PREFIX)?;
        self.menus.iter().find(|m| m.key == key)
    }

    /// The top-level entries the extension shows: one lazily served
    /// submenu per frame menu, in frame order.
    pub(crate) fn top_level(&self) -> Vec<MenuItem> {
        self.menus
            .iter()
            .map(|m| MenuItem {
                id: format!("{PREFIX}{}", m.key),
                label: m.label.clone(),
                item_type: "submenu".into(),
                enabled: true,
                submenu_id: format!("{PREFIX}{}", m.key),
                ..MenuItem::default()
            })
            .collect()
    }

    /// The items of the menu `submenu_id` names, sources chosen by `avail`.
    pub(crate) fn render(&self, submenu_id: &str, avail: &dyn Availability) -> Option<Vec<MenuItem>> {
        let menu = self.menu(submenu_id)?;
        Some(menu.items.iter().map(|i| to_wire(i, avail)).collect())
    }
}

/// The disabled row an empty frame menu shows: no source, so never run.
pub(crate) fn placeholder() -> Item {
    let mut item = Item::item(NO_ITEMS).with_provenance("placeholder");
    item.enabled = false;
    item
}

/// Separators neither leading, trailing nor doubled, at every level.
/// Submenus whose children are prefetched are cleaned too.
pub(crate) fn tidy(items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    for mut item in items {
        if item.is_separator() {
            if out.last().is_none_or(Item::is_separator) {
                continue;
            }
        } else if item.kind == Kind::Submenu {
            item.children = tidy(std::mem::take(&mut item.children));
        }
        out.push(item);
    }
    if out.last().is_some_and(Item::is_separator) {
        out.pop();
    }
    out
}
