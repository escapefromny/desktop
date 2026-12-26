//! G1-8: a popover is read only when a menu button (TOGGLE_BUTTON in
//! GTK3) owns it. A popover for any other widget (a confirmation on a
//! plain button, a context menu on a list, a popover on a label) is that
//! widget's: never read, entered or clicked.

use super::gtk3_fake::*;
use crate::atspi::gtk3::{item_id, Gtk3Error, Gtk3Menu, Gtk3MenuClient};
use crate::atspi::{CallError, Limits, NodeRef, WindowInfo};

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

/// A plain popover of `frame` for `owner`, as GTK3 exposes one: a box
/// holding a label and named buttons, a menu by its contents. Returns
/// (popover, buttons).
fn popover(
    t: &Gtk3Fake,
    frame: &NodeRef,
    owner: &NodeRef,
    labels: &[&str],
) -> (NodeRef, Vec<NodeRef>) {
    let pop = t.add(frame, PANEL, "", ON);
    t.popup_for(&pop, owner);
    let content = t.add(&pop, FILLER, "", ON);
    t.add(&content, LABEL, "Really?", ON);
    let buttons = labels
        .iter()
        .map(|l| t.item(&content, PUSH_BUTTON, l, ON, ""))
        .collect();
    (pop, buttons)
}

#[tokio::test]
async fn a_popover_for_anything_but_a_menu_button_is_never_read_entered_or_clicked() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    // Owners in the header bar, where a menu button's popover is read
    // (G1-11), so only their role decides. As GTK 3.24 exposes them
    // (dumped headlessly): a GtkButton is a PUSH_BUTTON, a GtkListBox a
    // LIST_BOX.
    let (header, content) = t.window_bars(&frame);
    let delete = t.item(&header, PUSH_BUTTON, "Delete...", ON, "");
    let rows = t.add(&content, LIST_BOX, "Rows", ON);
    let label = t.add(&header, LABEL, "Status", ON);
    let menu_button = t.item(&header, TOGGLE_BUTTON, "Options", ON, "");
    let (confirm, confirm_items) = popover(&t, &frame, &delete, &["Delete"]);
    let (context, context_items) = popover(&t, &frame, &rows, &["Rename Row", "Delete Row"]);
    let (info, info_items) = popover(&t, &frame, &label, &["More"]);
    let (_, menu_items) = popover(&t, &frame, &menu_button, &["About"]);
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert_eq!(titles(&snap.menus), vec!["Options"]);
    let stats = snap.read.unwrap();
    assert_eq!((stats.popovers_unowned, stats.popovers_ignored), (3, 0));
    let t = c.tree_for_tests();
    for p in [&confirm, &context, &info] {
        assert_eq!(t.count_on("children", p), 0, "{p} was entered");
    }
    for n in confirm_items
        .iter()
        .chain(&context_items)
        .chain(&info_items)
    {
        assert_eq!(
            c.click(&win(), &item_id(n)).await,
            Err(Gtk3Error::UnknownItem(n.path.clone()))
        );
        assert_eq!(t.count_on("action_entries", n), 0);
    }
    assert!(t.done().is_empty());
    // The menu button's popover is still a menu.
    c.click(&win(), &item_id(&menu_items[0])).await.unwrap();
    assert_eq!(t.done(), vec![(menu_items[0].clone(), 0)]);
}

#[tokio::test]
async fn an_owner_whose_role_cannot_be_read_owns_no_menu() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    // Deeper than the popover: the walk reaches the popover first.
    let (header, _) = t.window_bars(&frame);
    let btn = t.item(&header, TOGGLE_BUTTON, "Options", ON, "");
    let (pop, items) = popover(&t, &frame, &btn, &["About"]);
    t.fail("role", &btn, CallError::Gone("UnknownObject".into()));
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let snap = c.menus(&win()).await.unwrap();
    assert!(snap.menus.is_empty(), "{:?}", titles(&snap.menus));
    assert_eq!(snap.read.unwrap().popovers_unowned, 1);
    assert_eq!(c.tree_for_tests().count_on("children", &pop), 0);
    assert!(matches!(
        c.click(&win(), &item_id(&items[0])).await,
        Err(Gtk3Error::UnknownItem(_))
    ));
    // A slow owner fails the read, as any call that timed out does.
    c.tree_for_tests().clear_fail();
    c.tree_for_tests()
        .fail("role", &btn, CallError::Timeout("role".into()));
    c.forget(5, 1).await;
    assert!(matches!(
        c.menus(&win()).await,
        Err(Gtk3Error::Atspi(crate::atspi::AtspiError::Timeout(_)))
    ));
    assert!(c.tree_for_tests().done().is_empty());
}
