//! GTK3 in-tree menus through AT-SPI (plan item G1, finding F4, P0.6).
//!
//! GTK3 builds its popover menus and GtkMenus up front, so their items are
//! accessible nodes even while hidden: labels, mnemonics (Action key
//! binding), enabled state (ENABLED + SENSITIVE) and a Click action that
//! runs the item without showing the menu.
//!
//! ```text
//! let g1 = Gtk3MenuClient::new(session_conn.clone());
//! g1.focus_in(&win).await?;                 // on every FocusChanged: read again
//! let snap = g1.menus(&win).await?;        // on menu open: states only
//! for m in &snap.menus { m.title; m.items }  // plain Gtk3Menu / Gtk3Item
//! g1.click(&win, &item.id()).await?;        // "n:<path>", on activate
//! g1.forget(pid, window_id).await;          // on window close
//! ```
//!
//! Follows A1's rules (`super`): the window maps only to its own process's
//! application (by pid; a single frame titled otherwise is used but not
//! cached; a dialog titled like the window gets none), every call into the
//! app has a deadline (`Timeouts`: 250 ms reads, 1.5 s DoAction; a timeout
//! is that call's failure, never a reconnect), each window has its own
//! cache slot so a hung app holds up only its own windows, and a read
//! visits each node once and never follows a child of another application
//! (`scope.rs`).
//!
//! What counts as a menu (`read.rs`); everything else is ignored. Outside
//! menu bars, a menu button's menu is read only when the button sits in a
//! header bar, title bar or toolbar, by the chain the walk took to it
//! (`bars.rs`, G1-11): a menu button in a list row, a sidebar, content or
//! a stack page acts on that content, and is never read, entered or
//! clicked (`buttons_outside_bars`, `popovers_outside_bars`).
//! - a popover: a PANEL child of the frame with a POPUP_FOR relation (GTK3
//!   lists popovers as children of their window) to a menu button of this
//!   app (GtkMenuButton: TOGGLE_BUTTON) that the walk reached in a bar,
//!   whose visible page holds only
//!   containers, separators, labels and *named* buttons. A popover with an
//!   entry, a list or an unnamed button is a widget, not a menu. A popover
//!   for any other widget (a confirmation on a plain button, a context
//!   menu on a list or a view) acts on that widget or its selection: it is
//!   neither read nor entered (`popovers_unowned`, G1-8). GTK3 gives a
//!   plain GtkToggleButton the same role, so a popover on one is read as
//!   a menu button's (still only by its contents). Title: the owning
//!   button's description (tooltip), its name, or the popover's name.
//! - each MENU child of a MENU_BAR (title: its own name);
//! - a menu button's GtkMenu (a GtkMenuButton with `use_popover` off or a
//!   `popup`, a GtkMenuToolButton's arrow). GTK 3.24 lists the GtkMenu's
//!   items directly under the button (TOGGLE_BUTTON), with no MENU node
//!   between: a TOGGLE_BUTTON whose children are all menu items,
//!   separators or submenu items (MENU), at least one an item, is read as
//!   that menu (G1-9). Title: the button's description, else its name.
//!
//!   Titles of both kinds put the tooltip first (G1-12): GTK 3.24 names
//!   a menu button with no label or accessible name "Menu" (translated),
//!   so its name is never empty and says nothing, while the tooltip is
//!   the author's text (an icon-only header-bar button's usual label).
//!   A menu button with no tooltip keeps its name ("Main Menu", a label,
//!   or GTK's "Menu"). So a GtkMenuToolButton's menu, whose arrow has no
//!   tooltip, is titled "Menu": its own button, a
//!   PUSH_BUTTON beside the arrow, is not borrowed for the title, since a
//!   linked Button + MenuButton pair has the same shape and there the
//!   menu button's own name is right. That button is not a menu, and is
//!   never read or clicked. The read keeps GTK's "Menu" as the title and
//!   marks a title that is the button's name (`title_from_name`);
//!   `resolve::gtk3` reads GTK's own name ("Menu", or its `gtk30`
//!   translation in the app's locale: `default_name.rs`) as no title, so
//!   the frame places such a menu by section (gtk4-inject-r2 RB2-1).
//!
//!   A menu button that shows a text label, or that the app named, and
//!   has a tooltip is titled by the tooltip too (G1-13): a header-bar
//!   `MenuButton(label="Open")` with tooltip "Open a recent file" is
//!   titled "Open a recent file". GTK 3.24 gives no locale-independent
//!   sign of a visible label (dumped headlessly: the button has no
//!   children and no Text interface, and the same states and interfaces
//!   as an icon-only one). Only the name differs, and an icon-only
//!   button's name is GTK's translated "Menu", so telling them apart by
//!   name would title icon-only buttons "Menu" again in other locales.
//!
//! No other MENU or POPUP_MENU is read (`menus_unowned`). GTK 3.24 shows
//! one outside a menu bar only under a combo box, whose choices are a
//! form value (G1-1), and combo boxes are not entered.
//!
//! Popover submenus (`popover.rs`). A GtkPopoverMenu an app fills itself
//! lists all its pages under the popover; they are linked to their
//! openers up front by GTK's back buttons, or the popover is skipped
//! (`pages.rs`, G1-2). Limits found headlessly (fixture_gtk3_menu.py): a
//! model-built GtkPopoverMenu's GtkStack exposes only its visible page, so
//! its submenus are not in the tree, and their openers look exactly like
//! items. Such an opener is read as an item; when `click` finds that it
//! switched the page, it reads the submenu, remembers it under the opener
//! (shown as a submenu from then on), and clicks the page's back button,
//! only if it is GTK's (G1-3), to restore the popover. Popover check and
//! radio buttons never expose CHECKED (`checked: None`).
//!
//! Converting to K1's model: a `Gtk3Menu` is a source menu titled `title`
//! (role from its labels, as for any source); `Action`, `Check`, `Radio` →
//! an item with `Source::Gtk3Node { path: node.path }` and wire id
//! `item.id()` (`n:<path>`), toggle from `checked` when Some; `Submenu` →
//! submenu; `Separator` → separator; `Heading` → a disabled label item.
//! `accel` (GtkMenu only) is the item's own accelerator, in GTK syntax,
//! shown next to it (the node runs the item); `mnemonic` is for
//! display. Availability on menu open is `item.enabled` from `menus()`.

mod bars;
mod cache;
mod click;
mod client;
mod default_name;
mod page;
mod pages;
mod popover;
mod read;
mod scope;
mod submenu;
mod timed;
mod types;
mod zbus_tree;

use std::fmt;

pub use click::Clicked;
pub use client::{Gtk3MenuClient, Gtk3Snapshot};
pub use default_name::default_names;
pub use read::ReadStats;
pub use types::{
    enabled_bits, flatten, gtk_accel, item_id, parse_item_id, parse_key_binding, Gtk3Item, Gtk3Menu, ItemKind,
    MenuOrigin, ID_PREFIX,
};

#[cfg(test)]
pub(crate) use default_name::{candidates, languages, lookup, names_for};
#[cfg(test)]
pub(crate) use types::{role, state, RELATION_POPUP_FOR};

use super::{AtspiError, CallError, NodeRef, Tree};

/// One Action entry: name (GTK3: "Click") and key binding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionEntry {
    pub name: String,
    pub key_binding: String,
}

/// The AT-SPI calls G1 needs beyond A1's `Tree` (which has `state`).
/// Reads only, like `Tree`.
#[allow(async_fn_in_trait)]
pub trait MenuTree: Tree {
    /// `Accessible.GetRelationSet`: (relation type, targets).
    async fn relations(&self, node: &NodeRef) -> Result<Vec<(u32, Vec<NodeRef>)>, CallError>;
    /// The `Accessible.Description` property.
    async fn description(&self, node: &NodeRef) -> Result<String, CallError>;
    /// `Action.GetActions` with key bindings, in index order.
    async fn action_entries(&self, node: &NodeRef) -> Result<Vec<ActionEntry>, CallError>;
}

/// Why menus could not be read or an item not clicked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gtk3Error {
    /// Mapping the window or talking to the bus failed (A1's errors).
    Atspi(AtspiError),
    /// Not an `n:` id.
    BadId(String),
    /// No menu item of this window has that node (snake clicks only nodes
    /// it read from the app's own menus).
    UnknownItem(String),
    /// A submenu, separator or heading.
    NotAnItem(String),
    /// Not ENABLED + SENSITIVE right now.
    Disabled(String),
    /// The node lists no "click" or "activate" action now.
    NoClickAction(String),
    /// DoAction answered false.
    Refused(String),
    /// The node is gone (the menu was rebuilt); the window's cache is
    /// dropped, so the next `menus` reads it fresh. Never clicked by guess.
    ItemGone(String),
}

impl fmt::Display for Gtk3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Gtk3Error::Atspi(e) => write!(f, "{e}"),
            Gtk3Error::BadId(id) => write!(f, "not a GTK3 menu item id: {id:?}"),
            Gtk3Error::UnknownItem(p) => write!(f, "no menu item at {p} in this window"),
            Gtk3Error::NotAnItem(p) => write!(f, "{p} is not a clickable item"),
            Gtk3Error::Disabled(l) => write!(f, "menu item {l:?} is disabled"),
            Gtk3Error::NoClickAction(l) => write!(f, "menu item {l:?} has no click action"),
            Gtk3Error::Refused(l) => write!(f, "the app refused to click {l:?}"),
            Gtk3Error::ItemGone(p) => write!(f, "menu item {p} is gone"),
        }
    }
}

impl std::error::Error for Gtk3Error {}

impl From<AtspiError> for Gtk3Error {
    fn from(e: AtspiError) -> Self {
        Gtk3Error::Atspi(e)
    }
}

/// A failed call as the caller sees it: a dead bus is `Bus`, an app that
/// did not answer is `Timeout` (A1-5), anything else `Call`.
pub(crate) fn call_error(context: &str, e: CallError) -> Gtk3Error {
    Gtk3Error::Atspi(super::ensure::call_err(context, e))
}
