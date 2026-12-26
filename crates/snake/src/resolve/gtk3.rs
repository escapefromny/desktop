//! GTK3 in-tree menus (G1) as source menus for the frame (resolution step
//! 3), following the conversion `atspi::gtk3` documents: each menu is a
//! source menu titled by its title (its role found from its labels, as for
//! any source), each clickable item runs by its node (`n:<path>`), with
//! the enabled state and checkmark the read gave. A menu with no title
//! stays untitled (it used to be titled "Menu"): the frame places its
//! sections by vote (`frame::untitled`, gtk4-inject-r2 F2). So does a menu
//! titled only by GTK's own name for a menu button the app did not name
//! ("Menu", or its translation in the app's locale: `gtk_names`, from
//! `atspi::gtk3::default_names`; RB2-1). A menu bar's menu, or a tooltip,
//! titled "Menu" by the app keeps its title.

use crate::atspi::gtk3::{default_names, Gtk3Item, Gtk3Menu, ItemKind};
use crate::menu::{Item, Source, Toggle};

/// `menus` with GTK's names for the app `pid`, read only when a title
/// could be one.
pub(crate) fn menus_of(read: &[Gtk3Menu], pid: u32) -> Vec<Item> {
    let gtk_names = if read.iter().any(|m| m.title_from_name) { default_names(pid) } else { Vec::new() };
    menus(read, &gtk_names)
}

pub(crate) fn menus(read: &[Gtk3Menu], gtk_names: &[String]) -> Vec<Item> {
    read.iter()
        .map(|m| {
            let title = m.title.trim();
            let gtks = m.title_from_name && gtk_names.iter().any(|n| n == title);
            Item::submenu(if gtks { "" } else { title }, items(&m.items)).with_provenance("gtk3")
        })
        .filter(|m| m.children.iter().any(|c| !c.is_separator()))
        .collect()
}

fn items(read: &[Gtk3Item]) -> Vec<Item> {
    read.iter().filter_map(item).collect()
}

fn item(read: &Gtk3Item) -> Option<Item> {
    let label = read.label.trim();
    let mut item = match &read.kind {
        ItemKind::Separator => return Some(Item::separator().with_provenance("gtk3")),
        ItemKind::Submenu(children) => {
            let children = items(children);
            if label.is_empty() || children.is_empty() {
                return None;
            }
            Item::submenu(label, children)
        }
        // A section label: shown, never run.
        ItemKind::Heading => {
            let mut heading = Item::item(label);
            heading.enabled = false;
            heading
        }
        ItemKind::Action | ItemKind::Check { .. } | ItemKind::Radio { .. } => {
            let mut leaf = Item::item(label).with_source(Source::Gtk3Node { path: read.node.path.clone() });
            leaf.toggle = match read.kind {
                ItemKind::Check { checked: Some(on) } => Some(Toggle::Check(on)),
                ItemKind::Radio { checked: Some(on) } => Some(Toggle::Radio(on)),
                _ => None,
            };
            leaf.enabled = read.enabled;
            if let Some(accel) = read.accel.as_deref().filter(|a| !a.is_empty()) {
                leaf = leaf.with_accel(accel);
            }
            leaf
        }
    };
    if label.is_empty() {
        return None;
    }
    item.provenance = "gtk3".into();
    Some(item)
}
