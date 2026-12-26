mod actions_state;
mod activate;
mod fetch;
mod marker;
mod target;
mod tree;

use std::collections::HashMap;
use zbus::{proxy, zvariant, Result};

pub(crate) use actions_state::{describe_all, describe_all_bounded, ActionDesc};
pub(crate) use activate::{activate_gmenu_action, activate_on, ActionPaths};
pub(crate) use fetch::fetch_gmenu_submenu;
pub(crate) use marker::Marker;
pub(crate) use target::{split as split_target, Target};
pub(crate) use tree::{fetch_gmenu_tree, first_level};

/// What org.gtk.Menus.Start returns: (group, menu, items) for each menu.
pub(crate) type Groups = Vec<(u32, u32, Vec<HashMap<String, zvariant::OwnedValue>>)>;

// ---------------------------------------------------------------------------
// org.gtk.Menus proxy — GMenuModel protocol
// ---------------------------------------------------------------------------

#[proxy(interface = "org.gtk.Menus")]
pub(crate) trait GtkMenus {
    fn start(&self, group_ids: Vec<u32>) -> Result<Groups>;

    /// Sent without waiting for a reply: a busy app cannot hold up the
    /// menu it was asked for (S1-9), and it still unsubscribes in order,
    /// after the Start before it.
    #[zbus(no_reply)]
    fn end(&self, group_ids: Vec<u32>) -> Result<()>;
}

// ---------------------------------------------------------------------------
// org.gtk.Actions proxy — for invoking GMenuModel actions
// ---------------------------------------------------------------------------

#[proxy(interface = "org.gtk.Actions")]
pub(crate) trait GtkActions {
    fn activate(
        &self,
        action_name: &str,
        parameter: Vec<zvariant::OwnedValue>,
        platform_data: HashMap<String, zvariant::OwnedValue>,
    ) -> Result<()>;
}

#[cfg(test)]
mod tests;
