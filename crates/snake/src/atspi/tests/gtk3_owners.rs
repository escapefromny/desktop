//! G1-1: a menu outside a menu bar is read only when a menu button owns
//! it; a combo box (whose GtkMenu holds a form value's choices) is never
//! read, entered or clicked. G1-9: a menu button's GtkMenu as GTK 3.24
//! exposes it (items directly under the button) is read and clicked.

use super::gtk3_fake::*;
use super::gtk3_scene::render;
use crate::atspi::gtk3::{item_id, Gtk3Error, Gtk3Menu, Gtk3MenuClient, MenuOrigin};
use crate::atspi::{Limits, WindowInfo};

fn titles(menus: &[Gtk3Menu]) -> Vec<&str> {
    menus.iter().map(|m| m.title.as_str()).collect()
}

fn win() -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid: 5,
        app_id: String::new(),
        title: "W".into(),
    }
}

#[tokio::test]
async fn combo_boxes_are_never_read_entered_or_clicked() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    // As GTK 3.24 exposes a GtkComboBoxText (dumped headlessly): the combo
    // is named after its value, its GtkMenu holds the choices.
    let combo = t.item(&frame, COMBO_BOX, "Alpha", ON, "");
    let menu = t.add(&combo, MENU, "", ON);
    t.item(&menu, MENU_ITEM, "Alpha", ON, "");
    let beta = t.item(&menu, MENU_ITEM, "Beta", ON, "");
    // The same, deeper in the window.
    let form = t.add(&frame, PANEL, "", ON);
    let combo2 = t.item(&form, COMBO_BOX, "Small", ON, "");
    let menu2 = t.add(&combo2, MENU, "", ON);
    let large = t.item(&menu2, MENU_ITEM, "Large", ON, "");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", titles(&snap.menus));
    let t = c.tree_for_tests();
    for n in [&combo, &combo2] {
        assert_eq!(t.count_on("children", n), 0, "{n} was entered");
    }
    assert_eq!(snap.read.unwrap().menus_unowned, 0, "not even looked at");
    for n in [&beta, &large] {
        assert_eq!(
            c.click(&win(), &item_id(n)).await,
            Err(Gtk3Error::UnknownItem(n.path.clone()))
        );
    }
    assert!(t.done().is_empty());
}

#[tokio::test]
async fn a_menu_owned_by_anything_but_a_menu_button_is_not_read() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let panel = t.add(&frame, PANEL, "", ON);
    let m1 = t.add(&panel, MENU, "Panel Menu", ON);
    let i1 = t.item(&m1, MENU_ITEM, "One", ON, "o;;");
    let filler = t.add(&frame, FILLER, "", ON);
    let m2 = t.add(&filler, POPUP_MENU, "", ON);
    let i2 = t.item(&m2, MENU_ITEM, "Two", ON, "t;;");
    let label = t.add(&frame, LABEL, "x", ON);
    let m3 = t.add(&label, MENU, "", ON);
    t.item(&m3, MENU_ITEM, "Three", ON, "");
    // Directly under the frame: no owner at all.
    let m4 = t.add(&frame, MENU, "Loose", ON);
    t.item(&m4, MENU_ITEM, "Four", ON, "");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", titles(&snap.menus));
    assert_eq!(snap.read.unwrap().menus_unowned, 4);
    let t = c.tree_for_tests();
    for m in [&m1, &m2, &m3, &m4] {
        assert_eq!(t.count_on("children", m), 0, "{m} was entered");
    }
    for n in [&i1, &i2] {
        assert!(matches!(
            c.click(&win(), &item_id(n)).await,
            Err(Gtk3Error::UnknownItem(_))
        ));
    }
    assert!(t.done().is_empty());
}

/// G1-9: as GTK 3.24 exposes a GtkMenuButton's GtkMenu (dumped
/// headlessly): its items directly under the button, a submenu's item as a
/// MENU. A GtkMenuToolButton: its own PUSH_BUTTON and an arrow menu button
/// GTK names "Menu", side by side.
#[tokio::test]
async fn a_menu_buttons_gtk_menu_is_read_and_clicked() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, content) = t.window_bars(&frame);
    let toggle = t.item(&header, TOGGLE_BUTTON, "Options", ON, "<Alt>o");
    let small = t.item(&toggle, MENU_ITEM, "Small", ON, "s;;");
    t.add(&toggle, SEPARATOR, "", ON);
    t.item(&toggle, CHECK_MENU_ITEM, "Grid", ON, "g;;");
    let more = t.item(&toggle, MENU, "More", ON, "m;;");
    let deep = t.item(&more, MENU_ITEM, "Deep", ON, "d;;");
    // GtkToolbar > GtkToolItem > box (dumped headlessly).
    let toolbar = t.add(&content, TOOL_BAR, "", ON);
    let tool = t.add(&toolbar, PANEL, "", ON);
    let tool_box = t.add(&tool, FILLER, "", ON);
    let tool_button = t.item(&tool_box, PUSH_BUTTON, "ToolBtn", ON, "");
    let arrow = t.item(&tool_box, TOGGLE_BUTTON, "Menu", ON, "");
    let tool_item = t.item(&arrow, MENU_ITEM, "Tool Item", ON, "i;;");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(titles(&snap.menus), vec!["Options", "Menu"]);
    assert_eq!(snap.menus[0].mnemonic, Some('o'));
    assert_eq!(
        render(&snap.menus[0].items),
        "Small_s --- Grid_go More_m(Deep_d)"
    );
    assert_eq!(render(&snap.menus[1].items), "Tool Item_i");
    for (m, button) in [(&snap.menus[0], &toggle), (&snap.menus[1], &arrow)] {
        assert_eq!(
            m.origin,
            MenuOrigin::Menu {
                owner: button.clone(),
                menu: button.clone()
            }
        );
    }
    let stats = snap.read.unwrap();
    assert_eq!((stats.menus_unowned, stats.menus_failed), (0, 0));
    for n in [&small, &deep, &tool_item] {
        c.click(&win(), &item_id(n)).await.unwrap();
    }
    assert_eq!(
        c.tree_for_tests().done(),
        vec![(small, 0), (deep, 0), (tool_item, 0)]
    );
    // The submenu's item opens a submenu; the tool's own button is no item.
    assert_eq!(
        c.click(&win(), &item_id(&more)).await,
        Err(Gtk3Error::NotAnItem(more.path.clone()))
    );
    assert_eq!(
        c.click(&win(), &item_id(&tool_button)).await,
        Err(Gtk3Error::UnknownItem(tool_button.path.clone()))
    );
    assert_eq!(c.tree_for_tests().done().len(), 3);
}

/// Only a toggle button whose children are all menu entries, one of them
/// an item, is a menu button's GtkMenu; a combo box never is (G1-1).
#[tokio::test]
async fn other_buttons_are_not_menus() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    // In the header bar, where a menu button's GtkMenu would be read.
    let (header, content) = t.window_bars(&frame);
    // A plain toggle button: its label.
    let plain = t.item(&header, TOGGLE_BUTTON, "Bold", ON, "");
    t.add(&plain, LABEL, "Bold", ON);
    // Mixed children, only separators, an empty one.
    let mixed = t.item(&header, TOGGLE_BUTTON, "Mixed", ON, "");
    let m1 = t.item(&mixed, MENU_ITEM, "One", ON, "");
    t.add(&mixed, LABEL, "x", ON);
    let seps = t.item(&header, TOGGLE_BUTTON, "Seps", ON, "");
    t.add(&seps, SEPARATOR, "", ON);
    t.add(&seps, TEAROFF_MENU_ITEM, "", ON);
    t.item(&header, TOGGLE_BUTTON, "Empty", ON, "");
    // An item another application owns.
    let foreign = t.app_frame(":1.9", 9, "Other");
    let theirs = t.item(&foreign, MENU_ITEM, "Theirs", ON, "");
    let remote = t.item(&header, TOGGLE_BUTTON, "Remote", ON, "");
    t.link(&remote, &theirs);
    // Items under a push button or a combo box.
    let push = t.item(&header, PUSH_BUTTON, "Push", ON, "");
    let p1 = t.item(&push, MENU_ITEM, "Pushed", ON, "");
    let combo = t.item(&content, COMBO_BOX, "Alpha", ON, "");
    let beta = t.item(&combo, MENU_ITEM, "Beta", ON, "");
    // The nonexistent MENU under a push button stays unread.
    let m2 = t.add(&push, MENU, "", ON);
    t.item(&m2, MENU_ITEM, "Two", ON, "");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", titles(&snap.menus));
    let stats = snap.read.unwrap();
    assert_eq!((stats.menus_unowned, stats.menus_failed), (1, 0));
    let t = c.tree_for_tests();
    assert_eq!(t.count_on("children", &combo), 0);
    assert_eq!(t.count_bus(":1.9"), 0, "nothing of the other app was read");
    for n in [&m1, &theirs, &p1, &beta] {
        assert!(matches!(
            c.click(&win(), &item_id(n)).await,
            Err(Gtk3Error::UnknownItem(_))
        ));
    }
    assert!(t.done().is_empty());
}
