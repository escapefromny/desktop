//! Choosing an item's source when its menu is opened.
//!
//! Each source kind has an availability provider that says whether the
//! source exists right now and whether it is enabled. Later work items plug
//! in their own (one AT-SPI call per menu open for A1); K1 knows only the
//! exported menus, keystrokes, urls and commands.

use super::{Item, Source, Toggle};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Avail {
    /// The source can run the item now.
    Enabled,
    /// The source exists and says the item is disabled: the item is shown
    /// disabled rather than falling back to the next source, since the app
    /// has said the command cannot run now.
    Disabled,
    /// The source is not there; the next one is tried.
    Missing,
}

pub(crate) trait Availability {
    fn check(&self, item: &Item, source: &Source) -> Avail;

    /// The checkmark or radio `item` shows when run by `source` (the one
    /// `choose` picked). By default, the toggle its source gave when read;
    /// a provider with live state (exported actions, S1) answers its own.
    fn toggle(&self, item: &Item, _source: Option<&Source>) -> Option<Toggle> {
        item.toggle.clone()
    }
}

/// Availability as K1 knows it. Exported menu items report the enabled
/// state their source gave when the menu was read (the frame menus are
/// rebuilt on every open, so it is current); keystrokes, urls and commands
/// are always there; the sources other providers answer (exported actions,
/// `actions::avail::Live`; AT-SPI actions and GTK3 nodes, which have no
/// client yet) are missing here, which falls back to the item's keystroke.
pub(crate) struct Exported;

impl Availability for Exported {
    fn check(&self, item: &Item, source: &Source) -> Avail {
        match source {
            Source::GMenu { action, .. } if action.is_empty() => Avail::Missing,
            Source::GMenu { .. } | Source::Dbusmenu { .. } => {
                if item.enabled {
                    Avail::Enabled
                } else {
                    Avail::Disabled
                }
            }
            Source::Keys { accel } if accel.is_empty() => Avail::Missing,
            Source::Url(s) | Source::Exec(s) if s.is_empty() => Avail::Missing,
            Source::Keys { .. } | Source::Url(_) | Source::Exec(_) => Avail::Enabled,
            Source::GtkAction { .. } | Source::AtspiAction { .. } | Source::Gtk3Node { .. } => {
                Avail::Missing
            }
        }
    }
}

/// The source to run `item` by, and whether the item is enabled. The first
/// enabled source wins; a disabled one stops the search and disables the
/// item; with no source available the item is disabled.
pub(crate) fn choose<'a>(item: &'a Item, avail: &dyn Availability) -> (Option<&'a Source>, bool) {
    for source in &item.sources {
        match avail.check(item, source) {
            Avail::Enabled => return (Some(source), true),
            Avail::Disabled => return (Some(source), false),
            Avail::Missing => continue,
        }
    }
    (None, false)
}
