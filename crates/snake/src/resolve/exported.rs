//! Whether an exported menubar, as read on focus, has anything in it
//! (gtk4-inject-r3 G2). One with nothing is no export: resolution goes on
//! to step 3, as if the app exported nothing, so an exporter (the
//! gtk4-menus module before it fills its menubar, or one that finds no
//! menu in the window) never leaves the app worse off than the steps after.
//!
//! The two protocols are read to different depths on focus, and their
//! apps fill menus differently, so "nothing" differs:
//!
//! - GMenuModel: the top level and each top-level menu's own items are
//!   read. The export has items when a top-level item is a leaf, or a
//!   top-level menu holds a leaf or a nested submenu. Sections count by
//!   their items. A nested submenu counts as items (decision D3): it is
//!   a visible entry, and its contents are not read on focus. GMenuModel
//!   menus are complete when served (nothing fills on open), so empty
//!   menus are empty.
//! - dbusmenu: any top-level item other than a separator. Its apps (Qt,
//!   Electron) often fill a menu only when it is about to show, so a
//!   titled menu with no children yet still counts.
//!
//! And the frame's source menus for such a menubar, each top-level item
//! with the gtk4-menus module's marks applied (`marked_menus`).

use super::split::split;
use crate::gmenu::Marker;
use crate::menu::wire::{from_wire, Origin};
use crate::menu::{Item, MenuRole};
use crate::model::MenuItem;

/// Whether `menus`, an exported menubar's top level read from `origin`,
/// has any item.
pub(crate) fn has_items(menus: &[MenuItem], origin: Origin) -> bool {
    let shown = |m: &MenuItem| m.item_type != "separator";
    match origin {
        Origin::GMenu => menus.iter().any(|m| match m.item_type.as_str() {
            "separator" => false,
            "submenu" => m.children.iter().any(shown),
            _ => true,
        }),
        Origin::Dbusmenu | Origin::Curated => menus.iter().any(shown),
    }
}

/// The frame's source menus for an exported menubar's top level as read
/// (`daemon::frame_source`), each top-level item with its marks
/// (`gmenu::Marker`). The primary menu (marked `app`) is split by role
/// item by item, as the harvest splits the primary menu it reads
/// (`split`), so the frame places the same menu alike from either source.
pub(crate) fn marked_menus(menus: &[(MenuItem, Marker)], origin: Origin) -> Vec<Item> {
    let mut out = vec![];
    for (m, marker) in menus {
        let menu = marker.apply(from_wire(m, origin));
        match menu.role {
            Some(MenuRole::Untitled { primary: true }) => out.extend(split(menu.children, true, &menu.provenance)),
            _ => out.push(menu),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(label: &str) -> MenuItem {
        MenuItem { label: label.into(), item_type: "item".into(), ..MenuItem::default() }
    }

    fn separator() -> MenuItem {
        MenuItem { item_type: "separator".into(), ..MenuItem::default() }
    }

    fn menu(label: &str, children: Vec<MenuItem>) -> MenuItem {
        MenuItem { label: label.into(), item_type: "submenu".into(), children, ..MenuItem::default() }
    }

    #[test]
    fn nothing_and_separators_are_empty_for_both() {
        for origin in [Origin::GMenu, Origin::Dbusmenu] {
            assert!(!has_items(&[], origin));
            assert!(!has_items(&[separator(), separator()], origin));
        }
    }

    #[test]
    fn a_gmenu_of_empty_menus_is_empty() {
        let menus = [menu("File", vec![]), menu("", vec![]), menu("Edit", vec![separator()])];
        assert!(!has_items(&menus, Origin::GMenu));
        // The asymmetry: a dbusmenu app may fill those when they show.
        assert!(has_items(&menus, Origin::Dbusmenu));
    }

    #[test]
    fn a_gmenu_item_at_either_level_counts() {
        assert!(has_items(&[leaf("About")], Origin::GMenu), "a loose top-level item");
        assert!(has_items(&[menu("File", vec![]), menu("Edit", vec![leaf("Copy")])], Origin::GMenu));
        // An untitled menu (the module's, no label) with an item.
        assert!(has_items(&[menu("", vec![separator(), leaf("Sign")])], Origin::GMenu));
    }

    #[test]
    fn a_nested_gmenu_submenu_counts_unread() {
        assert!(has_items(&[menu("File", vec![menu("Recent", vec![])])], Origin::GMenu));
    }

    #[test]
    fn a_dbusmenu_top_level_item_counts() {
        assert!(has_items(&[separator(), leaf("Quit")], Origin::Dbusmenu));
        assert!(has_items(&[menu("File", vec![leaf("Save")])], Origin::Dbusmenu));
    }
}
