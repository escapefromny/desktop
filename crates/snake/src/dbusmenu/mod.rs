mod accel;
mod activate;
mod fetch;
mod layout;

use std::collections::HashMap;
use zbus::{proxy, zvariant, Result};

pub(crate) use activate::activate_dbusmenu_item;
pub(crate) use fetch::{fetch_dbusmenu_submenu, fetch_dbusmenu_toplevel};

// ---------------------------------------------------------------------------
// com.canonical.dbusmenu proxy — old Unity protocol
// ---------------------------------------------------------------------------

#[proxy(
    interface = "com.canonical.dbusmenu",
    default_path = "/com/canonical/dbusmenu"
)]
pub(crate) trait Dbusmenu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> Result<(u32, DbusmenuLayout)>;

    fn about_to_show(&self, id: i32) -> Result<bool>;

    /// Invoke a menu item action.
    fn event(
        &self,
        id: i32,
        event_id: &str,
        data: zvariant::Value<'_>,
        timestamp: u32,
    ) -> Result<()>;
}

pub(crate) type DbusmenuLayout = (
    i32,
    HashMap<String, zvariant::OwnedValue>,
    Vec<zvariant::OwnedValue>,
);
