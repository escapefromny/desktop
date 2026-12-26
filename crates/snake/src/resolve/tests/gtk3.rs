//! GTK3 menus (G1) as source menus: titles, `n:` sources, enabled state,
//! toggles, headings and submenus.

use super::*;
use crate::atspi::gtk3::{Gtk3Item, Gtk3Menu, ItemKind, MenuOrigin};
use crate::atspi::NodeRef;
use crate::menu::Toggle;
use crate::resolve::gtk3::menus;

fn node(path: &str) -> NodeRef {
    NodeRef::new(":1.5", path)
}

fn it(label: &str, path: &str, kind: ItemKind, enabled: bool) -> Gtk3Item {
    Gtk3Item { label: label.into(), mnemonic: None, accel: None, enabled, kind, node: node(path) }
}

/// A menu button's GtkMenu titled by the button's name (no tooltip).
fn gmenu(title: &str, items: Vec<Gtk3Item>) -> Gtk3Menu {
    Gtk3Menu { title: title.into(), title_from_name: true, mnemonic: None, origin: MenuOrigin::Menu { owner: node("/b"), menu: node("/m") }, items }
}

/// GTK's names for an unnamed menu button in a German app.
fn gtk_names() -> Vec<String> {
    vec!["Menu".into(), "Menü".into()]
}

#[test]
fn items_run_by_their_node_with_the_state_read() {
    let mut new = it("New", "/1", ItemKind::Action, true);
    new.accel = Some("<Control>n".into());
    let read = vec![gmenu("File", vec![
        new,
        it("Open", "/2", ItemKind::Action, false),
        it("", "/s", ItemKind::Separator, true),
        it("Grid", "/3", ItemKind::Check { checked: Some(true) }, true),
        it("Mode A", "/4", ItemKind::Radio { checked: None }, true),
        it("Display", "/h", ItemKind::Heading, true),
        it("More", "/5", ItemKind::Submenu(vec![it("Deep", "/6", ItemKind::Action, true)]), true),
    ])];
    let m = menus(&read, &gtk_names());
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].label, "File");
    let c = &m[0].children;
    assert_eq!(labels(c), ["New", "Open", "—", "Grid", "Mode A", "Display", "More"]);
    assert_eq!(c[0].sources, [Source::Gtk3Node { path: "/1".into() }]);
    // The accelerator is shown, never sent: the node runs the item.
    assert_eq!(c[0].accel, "<Control>n");
    assert!(c[0].enabled && !c[1].enabled);
    assert_eq!(c[3].toggle, Some(Toggle::Check(true)));
    assert_eq!(c[4].toggle, None);
    // A heading has no source: shown disabled.
    assert!(c[5].sources.is_empty() && !c[5].enabled);
    assert_eq!(c[6].children[0].sources, [Source::Gtk3Node { path: "/6".into() }]);
    assert!(c.iter().all(|i| i.provenance == "gtk3"));
}

#[test]
fn untitled_and_empty_menus() {
    let read = vec![
        gmenu("  ", vec![it("Frob", "/1", ItemKind::Action, true)]),
        gmenu("Empty", vec![it("", "/s", ItemKind::Separator, true)]),
        gmenu("Blank items", vec![it("", "/2", ItemKind::Action, true)]),
    ];
    let m = menus(&read, &gtk_names());
    // No title: untitled (F2), placed by the frame, never titled "Menu".
    assert_eq!(labels(&m), [""]);
    // An empty submenu is dropped.
    let sub = vec![gmenu("Tools", vec![it("Sub", "/7", ItemKind::Submenu(vec![]), true), it("Go", "/8", ItemKind::Action, true)])];
    assert_eq!(labels(&menus(&sub, &gtk_names())[0].children), ["Go"]);
}

/// RB2-1: GTK names a menu button the app did not name "Menu" (G1-12), so
/// a menu titled only by that name has no title of the app's: untitled.
#[test]
fn a_menu_titled_only_by_gtks_default_name_is_untitled() {
    let frob = || vec![it("Frob", "/1", ItemKind::Action, true)];
    let read = vec![gmenu("Menu", frob()), gmenu(" Menü ", frob())];
    assert_eq!(labels(&menus(&read, &gtk_names())), ["", ""]);
    // Only GTK's names, exactly: the app's own names are titles.
    let read = vec![gmenu("Main Menu", frob()), gmenu("menu", frob()), gmenu("Menu", frob())];
    assert_eq!(labels(&menus(&read, &["Menü".into()])), ["Main Menu", "menu", "Menu"]);
}

/// The app's "Menu" keeps its title: a menu bar's menu (its own name), or
/// a menu button's tooltip.
#[test]
fn a_menu_the_app_titled_menu_keeps_its_title() {
    let mut read = gmenu("Menu", vec![it("Frob", "/1", ItemKind::Action, true)]);
    read.title_from_name = false;
    assert_eq!(labels(&menus(&[read], &gtk_names())), ["Menu"]);
}
