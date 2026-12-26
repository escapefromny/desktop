//! G1-11: a menu button's menu (popover or GtkMenu) is read only when the
//! button sits in a header bar, title bar or toolbar. Menu buttons in list
//! rows, sidebars, content or stacks of content are never read, entered or
//! clicked. Shapes as GTK 3.24 exposes them (dumped headlessly).

use super::gtk3_fake::*;
use crate::atspi::gtk3::{item_id, Gtk3Error, Gtk3Menu, Gtk3MenuClient};
use crate::atspi::{NodeRef, WindowInfo};

/// GtkPaned (dumped headlessly).
const SPLIT_PANE: u32 = 53;

/// Each menu's first item: which menus were read, whatever their titles.
pub fn firsts(menus: &[Gtk3Menu]) -> Vec<&str> {
    menus.iter().map(|m| m.items[0].label.as_str()).collect()
}

pub fn win() -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid: 5,
        app_id: String::new(),
        title: "W".into(),
    }
}

/// A GtkMenuButton under `parent`, named "Menu" as GTK names it, with its
/// tooltip `tip`. With `popover`, a popover of `frame` holding one item
/// (a plain popover: its box and a named button), else a GtkMenu (`use_popover` off): its item
/// directly under the button. Returns (button, popover if any, item).
pub fn menu_button(
    t: &Gtk3Fake,
    frame: &NodeRef,
    parent: &NodeRef,
    tip: &str,
    popover: bool,
) -> (NodeRef, Option<NodeRef>, NodeRef) {
    let button = t.item(parent, TOGGLE_BUTTON, "Menu", ON, "");
    t.set_description(&button, tip);
    if !popover {
        let item = t.item(&button, MENU_ITEM, &format!("{tip} Item"), ON, "i;;");
        return (button, None, item);
    }
    let pop = t.add(frame, PANEL, "", ON);
    t.popup_for(&pop, &button);
    let page = t.add(&pop, FILLER, "", ON);
    let item = t.item(&page, PUSH_BUTTON, &format!("{tip} Item"), ON, "");
    (button, Some(pop), item)
}

/// Every button and popover in `refused` was never entered, its item is
/// unknown to `click`, and nothing ran.
pub async fn assert_refused(
    c: &Gtk3MenuClient<Gtk3Fake>,
    refused: &[(NodeRef, Option<NodeRef>, NodeRef)],
) {
    let t = c.tree_for_tests();
    for (button, pop, item) in refused {
        assert_eq!(t.count_on("children", button), 0, "{button} was entered");
        if let Some(pop) = pop {
            assert_eq!(t.count_on("children", pop), 0, "{pop} was entered");
        }
        assert_eq!(t.count_on("name", item), 0, "{item} was read");
        assert_eq!(
            c.click(&win(), &item_id(item)).await,
            Err(Gtk3Error::UnknownItem(item.path.clone()))
        );
    }
    assert!(t.done().is_empty(), "{:?}", t.done());
}

#[tokio::test]
async fn menu_buttons_in_list_rows_are_never_read_entered_or_clicked() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, content) = t.window_bars(&frame);
    let main = menu_button(&t, &frame, &header, "Main Menu", true);
    // GtkListBox "Accounts": FILLER > LIST_BOX > LIST_ITEM > FILLER > button
    // (the reviewer's probe): a popover row and a use_popover=False row.
    let list = t.add(&content, LIST_BOX, "Accounts", ON);
    let mut refused = Vec::new();
    for (tip, popover) in [("Row Options", true), ("Row Menu", false)] {
        let row = t.add(&list, LIST_ITEM, "", ON);
        let row_box = t.add(&row, FILLER, "", ON);
        t.add(&row_box, LABEL, "account", ON);
        refused.push(menu_button(&t, &frame, &row_box, tip, popover));
    }
    let c = Gtk3MenuClient::with_tree(t, Default::default());
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(firsts(&snap.menus), vec!["Main Menu Item"]);
    let stats = snap.read.unwrap();
    assert_eq!(
        (stats.buttons_outside_bars, stats.popovers_outside_bars),
        (2, 1)
    );
    assert_eq!((stats.popovers_unowned, stats.menus_failed), (0, 0));
    assert_refused(&c, &refused).await;
    c.click(&win(), &item_id(&main.2)).await.unwrap();
    assert_eq!(c.tree_for_tests().done(), vec![(main.2.clone(), 0)]);
}

/// Content, a sidebar, a stack page, a frame, an action bar, a split pane:
/// none of them is a header bar, title bar or toolbar.
#[tokio::test]
async fn menu_buttons_in_content_sidebars_and_stacks_are_never_read() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (_, content) = t.window_bars(&frame);
    let plain = t.add(&content, FILLER, "", ON);
    let paned = t.add(&content, SPLIT_PANE, "", ON);
    let sidebar = t.add(&paned, FILLER, "", ON);
    let stack = t.add(&paned, PANEL, "", ON);
    let stack_page = t.add(&stack, FILLER, "", ON);
    let gtk_frame = t.add(&content, PANEL, "Frm", ON);
    let action_bar = t.add(&content, PANEL, "", ON);
    let mut refused = Vec::new();
    for parent in [
        &content,
        &plain,
        &sidebar,
        &stack_page,
        &gtk_frame,
        &action_bar,
    ] {
        for popover in [true, false] {
            refused.push(menu_button(&t, &frame, parent, "Options", popover));
        }
    }
    let c = Gtk3MenuClient::with_tree(t, Default::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", firsts(&snap.menus));
    let stats = snap.read.unwrap();
    assert_eq!(
        (stats.buttons_outside_bars, stats.popovers_outside_bars),
        (12, 6)
    );
    assert_refused(&c, &refused).await;
}

/// The bars GTK 3.24 exposes: the window's title bar (a GtkHeaderBar: a
/// PANEL, or a custom one: a FILLER), a GtkToolbar's tool item, an
/// HdyTitleBar.
#[tokio::test]
async fn menu_buttons_in_header_bars_title_bars_and_toolbars_are_read() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let header = t.add(&frame, FILLER, "", ON);
    let content = t.add(&frame, FILLER, "", ON);
    let toolbar = t.add(&content, TOOL_BAR, "", ON);
    let tool_item = t.add(&toolbar, PANEL, "", ON);
    let tool_box = t.add(&tool_item, FILLER, "", ON);
    let title_bar = t.add(&content, TITLE_BAR, "", ON);
    let title_box = t.add(&title_bar, FILLER, "", ON);
    let mut read = Vec::new();
    for (parent, tip) in [
        (&header, "Head"),
        (&tool_box, "Tool"),
        (&title_box, "Title"),
    ] {
        for popover in [true, false] {
            let tip = format!("{tip} {}", if popover { "Popover" } else { "Menu" });
            read.push(menu_button(&t, &frame, parent, &tip, popover));
        }
    }
    let c = Gtk3MenuClient::with_tree(t, Default::default());
    let snap = c.menus(&win()).await.unwrap();
    let mut got = firsts(&snap.menus);
    got.sort();
    let mut want = vec![
        "Head Menu Item",
        "Head Popover Item",
        "Title Menu Item",
        "Title Popover Item",
        "Tool Menu Item",
        "Tool Popover Item",
    ];
    want.sort();
    assert_eq!(got, want);
    let stats = snap.read.unwrap();
    assert_eq!(
        (stats.buttons_outside_bars, stats.popovers_outside_bars),
        (0, 0)
    );
    for (_, _, item) in &read {
        c.click(&win(), &item_id(item)).await.unwrap();
    }
    assert_eq!(c.tree_for_tests().done().len(), 6);
}

/// A list row, even inside a bar, acts on its row.
#[tokio::test]
async fn a_list_row_inside_a_bar_is_still_a_row() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, content) = t.window_bars(&frame);
    let list = t.add(&header, LIST_BOX, "", ON);
    let row = t.add(&list, LIST_ITEM, "", ON);
    let toolbar = t.add(&content, TOOL_BAR, "", ON);
    let cell = t.add(&toolbar, TABLE_CELL, "", ON);
    // Each role alone refuses: a row under a plain box, and a list box
    // whose child is not a row.
    let bare_row = t.add(&t.add(&header, FILLER, "", ON), LIST_ITEM, "", ON);
    let list_box = t.add(&t.add(&toolbar, LIST_BOX, "", ON), FILLER, "", ON);
    let mut refused = Vec::new();
    for parent in [&row, &cell, &bare_row, &list_box] {
        for popover in [true, false] {
            refused.push(menu_button(&t, &frame, parent, "Row", popover));
        }
    }
    let c = Gtk3MenuClient::with_tree(t, Default::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", firsts(&snap.menus));
    let stats = snap.read.unwrap();
    assert_eq!(
        (stats.buttons_outside_bars, stats.popovers_outside_bars),
        (8, 4)
    );
    assert_refused(&c, &refused).await;
}

/// G1-14: a GtkNotebook placed inside a custom title bar
/// (`set_titlebar(Box{HeaderBar, Notebook})`, dumped headlessly as FILLER
/// > PAGE_TAB_LIST > PAGE_TAB > page): its pages are content. The header
/// bar beside it is still read.
#[tokio::test]
async fn a_notebook_page_inside_the_title_bar_is_content() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let title = t.add(&frame, FILLER, "", ON);
    t.add(&frame, FILLER, "", ON);
    let header = t.add(&title, PANEL, "", ON);
    let read = menu_button(&t, &frame, &header, "Head", true);
    let tabs = t.add(&title, PAGE_TAB_LIST, "", ON);
    let tab = t.add(&tabs, PAGE_TAB, "Page", ON);
    let page = t.add(&tab, FILLER, "", ON);
    // Each role alone refuses: a tab outside a tab list.
    let bare_tab = t.add(&t.add(&title, FILLER, "", ON), PAGE_TAB, "", ON);
    let mut refused = Vec::new();
    // On the page, directly on the tab, directly in the tab list, and on
    // a lone tab.
    for parent in [&page, &tab, &tabs, &bare_tab] {
        for popover in [true, false] {
            refused.push(menu_button(&t, &frame, parent, "Page", popover));
        }
    }
    let c = Gtk3MenuClient::with_tree(t, Default::default());
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(firsts(&snap.menus), vec!["Head Item"]);
    let stats = snap.read.unwrap();
    assert_eq!(
        (stats.buttons_outside_bars, stats.popovers_outside_bars),
        (8, 4)
    );
    assert_refused(&c, &refused).await;
    c.click(&win(), &item_id(&read.2)).await.unwrap();
}
