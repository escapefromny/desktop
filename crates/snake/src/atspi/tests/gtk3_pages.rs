//! G1-2: hand-built GtkPopoverMenus (every page listed under the popover,
//! as GTK 3.24 exposes them): submenus attached up front through GTK's
//! back buttons, or the popover skipped. Never flattened, never a back
//! button or an opener as an item.

use std::collections::HashMap;

use super::gtk3_fake::*;
use super::gtk3_scene::render;
use crate::atspi::gtk3::{
    flatten, item_id, Gtk3Error, Gtk3MenuClient, ItemKind, MenuOrigin, ReadStats,
};
use crate::atspi::{Limits, NodeRef, WindowInfo};

fn win() -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid: 5,
        app_id: String::new(),
        title: "W".into(),
    }
}

/// A window with one hand-built popover on a "Menu" button. Each page is
/// a list of labels: "#x" a heading, "-" a separator, "[]x" a check
/// button, else a button.
/// Returns the client, the popover, its pages and every button by label
/// (last wins).
struct Built {
    c: Gtk3MenuClient<Gtk3Fake>,
    pop: NodeRef,
    pages: Vec<NodeRef>,
    n: HashMap<String, NodeRef>,
}

fn popover(pages: &[&[&str]]) -> Built {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    let btn = t.item(&header, TOGGLE_BUTTON, "Menu", ON, "");
    let pop = t.add(&frame, PANEL, "", ON);
    t.popup_for(&pop, &btn);
    let mut nodes = HashMap::new();
    let mut page_nodes = Vec::new();
    for labels in pages {
        let page = t.add(&pop, FILLER, "", ON);
        for l in *labels {
            match *l {
                "-" => {
                    t.add(&page, SEPARATOR, "", ON);
                }
                h if h.starts_with('#') => {
                    t.add(&page, LABEL, &h[1..], ON);
                }
                c if c.starts_with("[]") => {
                    nodes.insert(c.to_string(), t.item(&page, CHECK_BOX, &c[2..], ON, ""));
                }
                b => {
                    nodes.insert(b.to_string(), t.item(&page, PUSH_BUTTON, b, ON, ""));
                }
            }
        }
        page_nodes.push(page);
    }
    Built {
        c: Gtk3MenuClient::with_tree(t, Limits::default()),
        pop,
        pages: page_nodes,
        n: nodes,
    }
}

async fn read(c: &Gtk3MenuClient<Gtk3Fake>) -> (Option<String>, ReadStats) {
    let snap = c.menus(&win()).await.unwrap();
    let stats = snap.read.clone().unwrap();
    assert!(snap.menus.len() <= 1);
    (snap.menus.first().map(|m| render(&m.items)), stats)
}

#[tokio::test]
async fn pages_linked_by_back_buttons_become_submenus() {
    let Built { c, pages, n, .. } = popover(&[
        &["Reset", "Sort By", "-", "View"],
        &[" Sort By ", "Name", "Date"],
        &["View", "Icons", "Details", "Columns"],
        &["Columns", "Size", "Type"],
    ]);
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(snap.menus.len(), 1);
    assert_eq!(
        render(&snap.menus[0].items),
        "Reset Sort By(Name Date) --- View(Icons Details Columns(Size Type))"
    );
    assert!(matches!(
        snap.menus[0].origin,
        MenuOrigin::Popover { stack: None, ref page, .. } if *page == pages[0]
    ));
    // Openers are submenus, not items; items run where they are.
    let all = flatten(&snap.menus[0].items);
    for opener in ["Sort By", "View", "Columns"] {
        let it = all.iter().find(|i| i.label == opener).unwrap();
        assert!(matches!(it.kind, ItemKind::Submenu(_)), "{opener}");
        assert_eq!(
            c.click(&win(), &it.id()).await,
            Err(Gtk3Error::NotAnItem(it.node.path.clone()))
        );
    }
    // Back buttons are left out (each label appears once: the opener).
    let labels: Vec<_> = all.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels.iter().filter(|l| **l == "Sort By").count(), 1);
    let done = c.click(&win(), &item_id(&n["Date"])).await.unwrap();
    assert!(!done.opened_submenu);
    let done = c.click(&win(), &item_id(&n["Size"])).await.unwrap();
    assert!(!done.opened_submenu);
    assert_eq!(
        c.tree_for_tests().done(),
        vec![(n["Date"].clone(), 0), (n["Size"].clone(), 0)],
        "no back or opener click of ours"
    );
}

#[tokio::test]
async fn the_docs_example_without_back_buttons_is_skipped() {
    // GTK3's GtkPopoverMenu docs: main Frob / More, page "more" Foo / Bar.
    let Built { c, n, .. } = popover(&[&["Frob", "More"], &["Foo", "Bar"]]);
    let (menu, stats) = read(&c).await;
    assert_eq!(menu, None);
    assert_eq!(stats.popovers_unlinked, 1);
    assert_eq!(stats.popovers_ignored, 0);
    for l in ["Frob", "More", "Foo", "Bar"] {
        assert!(matches!(
            c.click(&win(), &item_id(&n[l])).await,
            Err(Gtk3Error::UnknownItem(_))
        ));
    }
    assert!(c.tree_for_tests().done().is_empty());
}

#[tokio::test]
async fn pages_that_do_not_link_up_skip_the_popover() {
    for pages in [
        // A trailing back button labelled otherwise (the review's "Hdr").
        &[
            &["#Things", "Advanced", "Safe"][..],
            &["Danger Now", "Back"],
        ][..],
        // Two items carry the back button's label.
        &[&["Sort By", "Sort By"], &["Sort By", "Name"]],
        &[&["Sort By"], &["Sort By", "Name"], &["Sort By", "Date"]],
        // A cycle not reached from the main page.
        &[&["Reset"], &["A", "B"], &["B", "A"]],
        // A page that is not a menu (a heading first, no back button).
        &[&["Sort By"], &["#Sort By", "Name"]],
        // The only item labelled like the back button is a check button.
        &[&["[]Sort By"], &["Sort By", "Name"]],
        // A back button whose opener is on its own page only.
        &[&["Reset"], &["Name", "Name"]],
    ] {
        let c = popover(pages).c;
        let (menu, stats) = read(&c).await;
        assert_eq!(menu, None, "{pages:?}");
        assert_eq!(stats.popovers_unlinked, 1, "{pages:?}");
    }
}

#[tokio::test]
async fn a_main_page_that_is_no_menu_is_a_widget_popover() {
    let c = popover(&[&["#Only a label"], &["x", "Name"]]).c;
    let (menu, stats) = read(&c).await;
    assert_eq!(menu, None);
    assert_eq!((stats.popovers_ignored, stats.popovers_unlinked), (1, 0));
}

#[tokio::test]
async fn a_page_of_another_application_ignores_the_popover() {
    let Built { c, pop, .. } = popover(&[&["Reset", "Sort By"], &["Sort By", "Name"]]);
    let t = c.tree_for_tests();
    let other = t.app_frame(":1.66", 66, "Other");
    let foreign = t.add(&other, FILLER, "", ON);
    t.item(&foreign, PUSH_BUTTON, "Sort By", ON, "");
    t.item(&foreign, PUSH_BUTTON, "Evil", ON, "");
    t.link(&pop, &foreign);
    t.reset_counts();
    let (menu, stats) = read(&c).await;
    assert_eq!(menu, None);
    assert_eq!(stats.popovers_ignored, 1);
    assert_eq!(t.count_bus(":1.66"), 0, "nothing of the other app read");
}
