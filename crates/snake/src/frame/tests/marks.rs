//! Menus the gtk4-menus module exported (gtk4-inject P2-2, P2-3): their
//! items keep the module as their provenance wherever the frame places
//! them, and the primary menu, marked `app`, is split by role item by
//! item as the harvest's primary menu is (gtk4-inject-r4 H): only its
//! app-level items go to AppName.

use std::collections::HashMap;

use super::*;
use crate::gmenu::Marker;
use crate::resolve::exported::marked_menus;
use crate::menu::wire::Origin;
use crate::model::MenuItem;
use zbus::zvariant::{OwnedValue, Value};

const SOURCE: &str = "gtk4-menus 0.1.0";

fn leaf(label: &str, action: &str) -> MenuItem {
    MenuItem {
        id: format!("g:{action}"),
        label: label.into(),
        item_type: "item".into(),
        enabled: true,
        action: action.into(),
        ..MenuItem::default()
    }
}

fn submenu(label: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem { label: label.into(), item_type: "submenu".into(), enabled: true, children, ..MenuItem::default() }
}

/// The marks of a top-level item with these string attributes.
fn marks(attrs: &[(&str, &str)]) -> Marker {
    let ov = |s: &str| OwnedValue::try_from(Value::from(s)).unwrap();
    Marker::of(&attrs.iter().map(|(k, v)| (k.to_string(), ov(v))).collect::<HashMap<_, _>>())
}

/// The frame of an exported menubar, each top-level menu with its marks,
/// read as `daemon::frame_source` does.
pub(super) fn marked_frame(menus: Vec<(MenuItem, Marker)>) -> Frame {
    frame(marked_menus(&menus, Origin::GMenu))
}

fn primary() -> MenuItem {
    submenu(
        "Text Editor",
        vec![leaf("New Window", "app.new-window"), leaf("About Text Editor", "app.about"), leaf("Close Window", "win.close-window")],
    )
}

fn tools() -> MenuItem {
    submenu("Tools", vec![leaf("Frob", "app.frob")])
}

/// Provenance of the item labelled `label` in frame menu `key`.
fn from<'a>(f: &'a Frame, key: &str, label: &str) -> &'a str {
    &find(f, key, label).provenance
}

#[test]
fn marked_menus_keep_the_module_as_provenance_wherever_placed() {
    let src = marks(&[("x-efny-source", SOURCE)]);
    let f = marked_frame(vec![(primary(), src.clone()), (tools(), src)]);
    // Moved to the frame's places by dedupe, or left in their menus.
    assert_eq!(from(&f, "app", "About Text Editor"), SOURCE);
    assert_eq!(from(&f, "file", "Close Window"), SOURCE);
    assert_eq!(from(&f, "file", "New Window"), SOURCE);
    assert_eq!(from(&f, "other:0", "Frob"), SOURCE);
    // The frame's own items keep theirs.
    assert_eq!(from(&f, "edit", "Undo"), "baseline");
}

#[test]
fn unmarked_menus_and_unmarked_menus_beside_marked_ones_stay_gmenu() {
    let f = marked_frame(vec![(primary(), Marker::default()), (tools(), Marker::default())]);
    assert_eq!(from(&f, "app", "About Text Editor"), "gmenu");
    assert_eq!(from(&f, "file", "New Window"), "gmenu");
    assert_eq!(from(&f, "other:0", "Frob"), "gmenu");
    // Marks are per top-level menu.
    let f = marked_frame(vec![(primary(), marks(&[("x-efny-source", SOURCE)])), (tools(), Marker::default())]);
    assert_eq!(from(&f, "file", "New Window"), SOURCE);
    assert_eq!(from(&f, "other:0", "Frob"), "gmenu");
    // A source mark that does not name the module is no mark.
    let f = marked_frame(vec![(tools(), marks(&[("x-efny-source", "someone-else 1.0")]))]);
    assert_eq!(from(&f, "other:0", "Frob"), "gmenu");
}

#[test]
fn the_same_menubar_is_placed_alike_with_or_without_the_source_mark() {
    let src = marks(&[("x-efny-source", SOURCE)]);
    let marked = marked_frame(vec![(primary(), src.clone()), (tools(), src)]);
    let plain = marked_frame(vec![(primary(), Marker::default()), (tools(), Marker::default())]);
    assert_eq!(marked.keys(), plain.keys());
    for key in marked.keys() {
        assert_eq!(labels(&marked, key), labels(&plain, key), "{key}");
        assert_eq!(render_ids(&marked, key), render_ids(&plain, key), "{key}");
    }
}

fn app_marks() -> Marker {
    marks(&[("x-efny-source", SOURCE), ("x-efny-role", "app")])
}

#[test]
fn the_app_role_places_the_primary_menu_item_by_item() {
    // gtk4-inject-r4 H: the primary menu is split by role as the
    // harvest's is; only About goes to AppName. New Window and Close
    // Window are File's, as without the mark.
    let f = marked_frame(vec![(primary(), app_marks()), (tools(), marks(&[("x-efny-source", SOURCE)]))]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    assert_eq!(f.menus[4].label, "Tools");
    assert_eq!(labels(&f, "app")[..2], ["About Text Editor", "—"]);
    assert!(!labels(&f, "app").contains(&"New Window".to_string()));
    assert_eq!(labels(&f, "file"), ["New Window", "—", "Close Window"]);
    assert_eq!(render_ids(&f, "file"), ["g:app.new-window", "", "g:win.close-window"]);
    assert_eq!(from(&f, "file", "New Window"), SOURCE);
    assert_nothing_lost_but_quit(&f);
}

#[test]
fn the_app_role_dedupes_with_the_frames_own_and_the_apps_other_menus() {
    // The app's Quit merges into the shell's builtin Quit; an About in
    // another of its menus is the same command and shows once.
    let mut primary = primary();
    primary.children.push(leaf("Quit", "app.quit"));
    let help = submenu("Help", vec![leaf("About Text Editor", "app.about"), leaf("Manual", "app.help")]);
    let f = marked_frame(vec![(primary, app_marks()), (help, Marker::default())]);
    let all = everywhere(&f);
    assert_eq!(all.iter().filter(|(_, l)| l == "About Text Editor").count(), 1, "{all:?}");
    assert_eq!(all.iter().filter(|(_, l)| l == "Quit" || l == "[quit-app]").count(), 1, "{all:?}");
    assert_eq!(all.iter().find(|(_, l)| l == "About Text Editor").unwrap().0, "app");
    assert!(!render_ids(&f, "app").contains(&"g:app.quit".to_string()));
}

#[test]
fn without_the_role_the_primary_menu_is_placed_by_its_actions() {
    for marker in [Marker::default(), marks(&[("x-efny-source", SOURCE)]), marks(&[("x-efny-role", "app")]), marks(&[("x-efny-source", SOURCE), ("x-efny-role", "file")])] {
        let f = marked_frame(vec![(primary(), marker.clone()), (tools(), Marker::default())]);
        // New Window and Close Window vote File.
        assert_eq!(labels(&f, "file"), ["New Window", "—", "Close Window"], "{marker:?}");
        assert!(!labels(&f, "app").contains(&"New Window".to_string()), "{marker:?}");
    }
}

/// Every item of the source shows somewhere in the frame, but its Quit.
fn assert_nothing_lost_but_quit(f: &Frame) {
    let all: Vec<String> = everywhere(f).into_iter().map(|(_, l)| l).collect();
    for label in ["New Window", "About Text Editor", "Close Window", "Frob"] {
        assert!(all.contains(&label.to_string()), "{label} lost: {all:?}");
    }
}
