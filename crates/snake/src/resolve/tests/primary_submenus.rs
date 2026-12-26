//! Submenus in the menus the gtk4-menus module exports (R4-1). A
//! GMenuModel serves a nested submenu lazily: on focus the module's menu
//! holds it with its id and no children (`gmenu::tree`). Rule 1 takes
//! nothing from it, so it stays, wherever its menu is placed.
//!
//! Parity with the harvest, which reads the same submenu's children from
//! the `.ui`, means the submenu's label and its place in the frame, not
//! its unread children: those the module's menu reads when it opens.

use std::collections::HashMap;

use super::primary_fixtures::{frame_of, menu_labels, shape, v};
use super::*;
use crate::gmenu::Marker;
use crate::menu::wire::Origin;
use crate::model::MenuItem;
use crate::resolve::exported::marked_menus;
use crate::resolve::harvested::Harvested;
use zbus::zvariant::{OwnedValue, Value};

pub(super) fn leaf(label: &str, action: &str) -> MenuItem {
    MenuItem { id: format!("g:{action}"), label: label.into(), item_type: "item".into(), enabled: true, action: action.into(), ..MenuItem::default() }
}

pub(super) fn separator() -> MenuItem {
    MenuItem { item_type: "separator".into(), ..MenuItem::default() }
}

/// A submenu as the module serves it: `children` read (a top-level menu)
/// or, with `children` empty, lazily by `id`.
pub(super) fn submenu(label: &str, id: &str, children: Vec<MenuItem>) -> MenuItem {
    MenuItem { label: label.into(), item_type: "submenu".into(), enabled: true, submenu_id: id.into(), children, ..MenuItem::default() }
}

/// The module's menubar of one top-level menu marked `role` (`app` or
/// `untitled`), read as `daemon::frame_source` reads it.
pub(super) fn module(label: &str, role: &str, children: Vec<MenuItem>) -> Vec<Item> {
    let ov = |s: &str| OwnedValue::try_from(Value::from(s)).unwrap();
    let marks = Marker::of(&HashMap::from([
        ("x-efny-source".to_string(), ov("gtk4-menus 0.1.0")),
        ("x-efny-role".to_string(), ov(role)),
    ]));
    marked_menus(&[(submenu(label, "", children), marks)], Origin::GMenu)
}

/// The frame item labelled `label` (mnemonics kept) in frame menu `key`.
fn item<'a>(f: &'a Frame, key: &str, label: &str) -> &'a Item {
    let m = f.menus.iter().find(|m| m.key == key).unwrap_or_else(|| panic!("no {key}"));
    m.items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no {label} in {key}: {:?}", menu_labels(f, key)))
}

#[test]
fn a_lazy_submenu_of_the_modules_untitled_menu_stays() {
    let f = frame_of("Foo", module("", "untitled", vec![leaf("Frob", "win.frob"), submenu("Language", "g:7", vec![])]));
    assert_eq!(menu_labels(&f, "view"), v(&["Frob", "Language", "—", "[fullscreen]"]));
    assert_eq!(item(&f, "view", "Language").submenu_id, "g:7");
}

#[test]
fn a_lazy_submenu_of_the_modules_primary_menu_stays() {
    // Nothing in the menu has a role: split leaves it all untitled.
    let f = frame_of("Foo", module("Foo", "app", vec![leaf("Frob", "win.frob"), submenu("Language", "g:7", vec![])]));
    assert_eq!(menu_labels(&f, "view"), v(&["Frob", "Language", "—", "[fullscreen]"]));
    assert_eq!(item(&f, "view", "Language").submenu_id, "g:7");
    // Beside rule 1's About, in a section of its own.
    let f = frame_of(
        "Foo",
        module("Foo", "app", vec![leaf("Frob", "win.frob"), separator(), submenu("Language", "g:7", vec![]), leaf("About Foo", "app.about")]),
    );
    assert_eq!(menu_labels(&f, "view"), v(&["Frob", "—", "Language", "—", "[fullscreen]"]));
    assert_eq!(menu_labels(&f, "app")[0], "About Foo");
}

/// A primary menu with two submenus: Export beside Print (File by its
/// section), Language alone (no votes: View).
const PRIMARY: &str = r#"<menu id="primary_menu">
  <section><item><attribute name="label">New Window</attribute><attribute name="action">app.new-window</attribute></item></section>
  <section><item><attribute name="label">Print…</attribute><attribute name="action">win.print</attribute></item>
    <submenu><attribute name="label">Export</attribute>
      <item><attribute name="label">As PDF</attribute><attribute name="action">win.export-pdf</attribute></item>
      <item><attribute name="label">As Image</attribute><attribute name="action">win.export-image</attribute></item>
    </submenu></section>
  <section><submenu><attribute name="label">Language</attribute>
      <item><attribute name="label">English</attribute><attribute name="action">win.language</attribute><attribute name="target">en</attribute></item>
      <item><attribute name="label">French</attribute><attribute name="action">win.language</attribute><attribute name="target">fr</attribute></item>
    </submenu></section>
  <section><item><attribute name="label">Help</attribute><attribute name="action">app.help</attribute></item>
    <item><attribute name="label">About Foo</attribute><attribute name="action">app.about</attribute></item></section>
</menu>"#;

fn harvested() -> Vec<Item> {
    let button = "<child type=\"end\"><object class=\"GtkMenuButton\"><property name=\"menu-model\">primary_menu</property><property name=\"primary\">true</property></object></child>";
    let d = draft(&ui(&format!("{PRIMARY}<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwHeaderBar\">{button}</object></child></template>")));
    assert!(d.menus.iter().any(|m| m.primary), "{:?}", d.menus);
    Harvested::from_draft(&d).menus
}

/// The same menu as the module exports it: its submenus lazy.
fn exported() -> Vec<Item> {
    module(
        "Foo",
        "app",
        vec![
            leaf("New Window", "app.new-window"),
            separator(),
            leaf("Print…", "win.print"),
            submenu("Export", "g:1", vec![]),
            separator(),
            submenu("Language", "g:2", vec![]),
            separator(),
            leaf("Help", "app.help"),
            leaf("About Foo", "app.about"),
        ],
    )
}

#[test]
fn a_primary_menu_with_submenus_from_either_source() {
    let (harvest, module) = (frame_of("Foo", harvested()), frame_of("Foo", exported()));
    for (source, f) in [("harvest", &harvest), ("module", &module)] {
        assert_eq!(menu_labels(f, "app")[0], "About Foo", "{source}");
        assert_eq!(menu_labels(f, "file"), v(&["New Window", "—", "Print…", "Export", "—", "Close Window"]), "{source}");
        assert_eq!(menu_labels(f, "view"), v(&["Language", "—", "[fullscreen]"]), "{source}");
        assert_eq!(menu_labels(f, "help"), v(&["Help"]), "{source}");
    }
    // Same labels, same places; the children differ only by when they
    // are read.
    assert_eq!(shape(&module), shape(&harvest));
    let children = |f: &Frame, key: &str, label: &str| item(f, key, label).children.iter().map(|i| i.label.clone()).collect::<Vec<_>>();
    assert_eq!(children(&harvest, "file", "Export"), ["As PDF", "As Image"]);
    assert_eq!(children(&harvest, "view", "Language"), ["English", "French"]);
    assert!(children(&module, "file", "Export").is_empty());
    assert_eq!(item(&module, "view", "Language").submenu_id, "g:2");
}
