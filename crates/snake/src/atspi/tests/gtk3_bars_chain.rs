//! G1-11: the ancestor chain fails closed. The window's title bar is the
//! frame's first child only when the frame lists exactly a title bar and
//! content (besides popovers and menu bars); an ancestor whose role cannot
//! be read, a chain deeper than `max_depth`, and an owner in another frame
//! or application all refuse the menu.

use super::gtk3_bars::{assert_refused, firsts, menu_button, win};
use super::gtk3_fake::*;
use crate::atspi::gtk3::{item_id, Gtk3MenuClient};
use crate::atspi::{CallError, Limits};

#[tokio::test]
async fn a_menu_bar_beside_the_title_bar_and_content_is_not_counted() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    // GtkApplicationWindow (dumped): [title bar, content, popovers, menu bar].
    let (header, _) = t.window_bars(&frame);
    let read = menu_button(&t, &frame, &header, "Head", true);
    let bar = t.add(&frame, MENU_BAR, "", ON);
    let file = t.item(&bar, MENU, "File", ON, "");
    t.item(&file, MENU_ITEM, "Quit", ON, "");
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(firsts(&snap.menus), vec!["Head Item", "Quit"]);
    c.click(&win(), &item_id(&read.2)).await.unwrap();
}

/// No title bar (a server-decorated window): the one child is content,
/// whatever its role. More than two children: not a shape GTK makes.
#[tokio::test]
async fn a_frame_without_exactly_a_title_bar_and_content_has_no_title_bar() {
    for kids in [1, 3] {
        let t = Gtk3Fake::new();
        let frame = t.app_frame(":1.2", 5, "W");
        let first = t.add(&frame, PANEL, "", ON);
        for _ in 1..kids {
            t.add(&frame, FILLER, "", ON);
        }
        let bar = t.add(&frame, MENU_BAR, "", ON);
        let file = t.item(&bar, MENU, "File", ON, "");
        t.item(&file, MENU_ITEM, "Quit", ON, "");
        let refused = vec![
            menu_button(&t, &frame, &first, "Pop", true),
            menu_button(&t, &frame, &first, "Gtk", false),
        ];
        let c = Gtk3MenuClient::with_tree(t, Limits::default());
        let snap = c.menus(&win()).await.unwrap();
        // Real menu bars are read wherever they are.
        assert_eq!(firsts(&snap.menus), vec!["Quit"], "{kids} children");
        assert_refused(&c, &refused).await;
    }
}

/// The window's content is the menu button itself (GTK's default title
/// bar beside it): it is in no bar.
#[tokio::test]
async fn a_menu_button_that_is_the_content_is_in_no_bar() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let header = t.add(&frame, PANEL, "", ON);
    t.item(&header, PUSH_BUTTON, "Close", ON, "");
    let refused = vec![menu_button(&t, &frame, &frame, "Content", true)];
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", firsts(&snap.menus));
    assert_eq!(snap.read.unwrap().popovers_outside_bars, 1);
    assert_refused(&c, &refused).await;
}

/// A frame child whose role or relations cannot be read: which child is
/// the title bar is unknown, so there is none.
#[tokio::test]
async fn an_unreadable_frame_child_leaves_no_title_bar() {
    for method in ["role", "relations"] {
        let t = Gtk3Fake::new();
        let frame = t.app_frame(":1.2", 5, "W");
        let (header, _) = t.window_bars(&frame);
        let odd = t.add(&frame, PANEL, "", ON);
        t.fail(method, &odd, CallError::Gone("UnknownObject".into()));
        let refused = vec![
            menu_button(&t, &frame, &header, "Pop", true),
            menu_button(&t, &frame, &header, "Gtk", false),
        ];
        let c = Gtk3MenuClient::with_tree(t, Limits::default());
        let snap = c.menus(&win()).await.unwrap();
        assert!(snap.menus.is_empty(), "{method}: {:?}", firsts(&snap.menus));
        assert_refused(&c, &refused).await;
    }
}

#[tokio::test]
async fn an_ancestor_whose_role_cannot_be_read_refuses_the_button() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    let odd = t.add(&header, FILLER, "", ON);
    t.fail("role", &odd, CallError::Gone("UnknownObject".into()));
    let refused = vec![
        menu_button(&t, &frame, &odd, "Pop", true),
        menu_button(&t, &frame, &odd, "Gtk", false),
    ];
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", firsts(&snap.menus));
    // The walk never reached the owner: not a menu button it knows.
    assert_eq!(snap.read.unwrap().popovers_unowned, 1);
    assert_refused(&c, &refused).await;
}

#[tokio::test]
async fn a_chain_deeper_than_max_depth_refuses_the_button() {
    let limits = Limits {
        max_depth: 4,
        ..Limits::default()
    };
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    // header (1) > box (2) > box (3) > button (4 == max_depth): read, its
    // chain exactly max_depth links long. Depth 5: beyond the walk.
    let shallow = t.add(&t.add(&header, FILLER, "", ON), FILLER, "", ON);
    let ok = menu_button(&t, &frame, &shallow, "Near", true);
    let near_menu = menu_button(&t, &frame, &shallow, "Edge", false);
    let mut deep = shallow.clone();
    for _ in 0..2 {
        deep = t.add(&deep, FILLER, "", ON);
    }
    let refused = vec![
        menu_button(&t, &frame, &deep, "Pop", true),
        menu_button(&t, &frame, &deep, "Gtk", false),
    ];
    let c = Gtk3MenuClient::with_tree(t, limits);
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(firsts(&snap.menus), vec!["Near Item", "Edge Item"]);
    let stats = snap.read.unwrap();
    assert!(stats.truncated);
    assert_eq!(stats.popovers_unowned, 1);
    assert_eq!(stats.buttons_outside_bars, 0);
    assert_refused(&c, &refused).await;
    c.click(&win(), &item_id(&ok.2)).await.unwrap();
    c.click(&win(), &item_id(&near_menu.2)).await.unwrap();
}

/// A popover of this window for a menu button in another window of the
/// same app, or in another app, leaves the frame: never read.
#[tokio::test]
async fn an_owner_outside_the_frame_owns_no_menu() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    t.window_bars(&frame);
    let app = crate::atspi::NodeRef::new(":1.2", "/org/a11y/atspi/accessible/root");
    let other = t.add(&app, crate::atspi::ROLE_FRAME, "Other Window", ON);
    let (other_header, _) = t.window_bars(&other);
    let foreign = t.app_frame(":1.9", 9, "Other App");
    let (foreign_header, _) = t.window_bars(&foreign);
    let mut refused = Vec::new();
    for header in [&other_header, &foreign_header] {
        let (button, _, _) = menu_button(&t, &other, header, "Elsewhere", false);
        let pop = t.add(&frame, PANEL, "", ON);
        t.popup_for(&pop, &button);
        let item = t.item(&pop, PUSH_BUTTON, "Hijack", ON, "");
        refused.push((button, Some(pop), item));
    }
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", firsts(&snap.menus));
    assert_eq!(snap.read.unwrap().popovers_unowned, 2);
    let t = c.tree_for_tests();
    assert_eq!(t.count_bus(":1.9"), 0, "nothing of the other app read");
    for (_, pop, item) in &refused {
        assert_eq!(t.count_on("children", pop.as_ref().unwrap()), 0);
        assert!(c.click(&win(), &item_id(item)).await.is_err());
    }
    assert!(t.done().is_empty());
}
