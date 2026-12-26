//! The availability provider for exported actions: one DescribeAll table
//! read when a menu opens answers every `Source::GtkAction` in it, with
//! live enabled and toggle state. Other sources are answered as K1 does.

use super::value::{parameter, toggle};
use super::ActionTable;
use crate::menu::avail::{Avail, Availability, Exported};
use crate::menu::{Item, Source, Toggle};

/// Availability with the app's exported actions as they are now.
#[derive(Debug, Default)]
pub(crate) struct Live {
    pub(crate) table: ActionTable,
}

impl Availability for Live {
    /// An exported action is there when the app exports it and the item's
    /// target fits its parameter; then it is enabled or disabled as the
    /// app says. An action that is absent, or that the item could not
    /// call with the right parameter, is missing, so the next source (the
    /// keystroke) is tried.
    fn check(&self, item: &Item, source: &Source) -> Avail {
        let Source::GtkAction { name, target } = source else {
            return Exported.check(item, source);
        };
        match self.table.get(name) {
            Some(desc) if parameter(desc, target.as_deref()).is_some() => {
                if desc.enabled {
                    Avail::Enabled
                } else {
                    Avail::Disabled
                }
            }
            _ => Avail::Missing,
        }
    }

    /// An item run by an exported action shows that action's state; any
    /// other keeps the toggle its source gave.
    fn toggle(&self, item: &Item, source: Option<&Source>) -> Option<Toggle> {
        match source {
            Some(Source::GtkAction { name, target }) => {
                self.table.get(name).and_then(|desc| toggle(desc, target.as_deref()))
            }
            _ => item.toggle.clone(),
        }
    }
}

/// Whether any item of `items`, at any depth, can be run by an exported
/// action, so that opening the menu needs the action table.
pub(crate) fn uses_actions(items: &[Item]) -> bool {
    items.iter().any(|i| {
        i.sources.iter().any(|s| matches!(s, Source::GtkAction { .. })) || uses_actions(&i.children)
    })
}
