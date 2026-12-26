//! G1 under A1's mapping and walk rules: the window's own process only
//! (A1-2), a frame titled otherwise used but not cached and a dialog given
//! none (A1-3), each node read once and nothing of another app (A1-4), and
//! a fresh read on every focus (A1-6).

use super::gtk3_fake::*;
use super::gtk3_scene::{render, scene};
use crate::atspi::gtk3::{item_id, Gtk3Error, Gtk3Menu};
use crate::atspi::{AtspiError, NodeRef, Tree, WindowInfo};

fn titles(menus: &[Gtk3Menu]) -> Vec<&str> {
    menus.iter().map(|m| m.title.as_str()).collect()
}

#[tokio::test]
async fn a_window_maps_only_to_its_own_process() {
    let s = scene();
    // Same app id and title, another process (a second instance with
    // accessibility off): never the first instance's menus.
    let twin = WindowInfo {
        pid: 78,
        ..s.win.clone()
    };
    let err = s.client.menus(&twin).await.unwrap_err();
    assert!(
        matches!(err, Gtk3Error::Atspi(AtspiError::NoApp { pid: 78, .. })),
        "{err:?}"
    );
    let err = s.client.click(&twin, &item_id(&s.poke)).await.unwrap_err();
    assert!(matches!(err, Gtk3Error::Atspi(AtspiError::NoApp { .. })));
    assert!(s.fake().done().is_empty());
}

#[tokio::test]
async fn a_frame_titled_otherwise_is_read_but_not_cached_and_a_dialog_gets_none() {
    let s = scene();
    let retitled = WindowInfo {
        title: "Snake Fixture — renamed".into(),
        ..s.win.clone()
    };
    for _ in 0..2 {
        let snap = s.client.menus(&retitled).await.unwrap();
        assert!(snap.read.is_some(), "read every time");
        assert_eq!(titles(&snap.menus), vec!["Main Menu", "Tools", "File"]);
    }
    let app = NodeRef::new(":1.9", "/org/a11y/atspi/accessible/root");
    s.fake().add(&app, 16, "Preferences", ON);
    let dialog = WindowInfo {
        window_id: 4,
        title: "Preferences".into(),
        ..s.win.clone()
    };
    let err = s.client.menus(&dialog).await.unwrap_err();
    assert_eq!(err, Gtk3Error::Atspi(AtspiError::NoFrame));
}

#[tokio::test]
async fn each_node_is_read_once_even_in_a_cyclic_tree() {
    let s = scene();
    let t = s.fake();
    let bar = t.children_of(&s.content)[0].clone();
    t.link(&s.content, &s.frame); // back up to the frame
    t.link(&s.content, &bar); // the menu bar listed twice
    t.link(&s.file, &s.new); // an item listed twice
    t.link(&s.page, &s.page); // a page that contains itself
    let snap = s.client.menus(&s.win).await.unwrap();
    assert_eq!(titles(&snap.menus), vec!["Main Menu", "Tools", "File"]);
    assert_eq!(
        render(&snap.menus[2].items),
        "New_n Open- --- Show Toolbar_tx Recent_r(Recent One_o)"
    );
    assert!(render(&snap.menus[0].items).starts_with("Poke_p Gated"));
    assert_eq!(t.count_on("children", &s.frame), 1);
    assert_eq!(t.count_on("children", &bar), 1);
    assert_eq!(t.count_on("name", &s.new), 1);
}

#[tokio::test]
async fn nothing_of_another_app_is_read_or_clicked() {
    let s = scene();
    let t = s.fake();
    let other = t.app_frame(":1.8", 88, "Other");
    let bar = t.add(&other, MENU_BAR, "", ON);
    let evil = t.item(&bar, MENU, "Evil", ON, "");
    let wipe = t.item(&evil, MENU_ITEM, "Delete All", ON, "");
    let foreign_btn = t.item(&other, PUSH_BUTTON, "Foreign", ON, "");
    let foreign_page = t.add(&other, FILLER, "", ON);
    t.item(&foreign_page, PUSH_BUTTON, "Far Away", ON, "");
    // Linked into this window in every place a read looks.
    t.link(&s.content, &bar);
    t.link(&s.file, &wipe);
    let tb = t.children_of(&t.children_of(&t.children_of(&s.tools_pop)[0])[0])[0].clone();
    t.link(&tb, &foreign_btn);
    // A popover of this window popping up for another app's button.
    let pop = t.add(&s.frame, PANEL, "", ON);
    t.popup_for(&pop, &foreign_btn);
    t.item(&pop, PUSH_BUTTON, "Hijack", ON, "");
    // A popover whose stack shows another app's page.
    let btn = t.item(&s.header, TOGGLE_BUTTON, "Remote", ON, "");
    let rpop = t.add(&s.frame, PANEL, "", ON);
    t.popup_for(&rpop, &btn);
    let rstack = t.add(&rpop, PANEL, "", ON);
    t.link(&rstack, &foreign_page);
    t.reset_counts();

    let snap = s.client.menus(&s.win).await.unwrap();
    assert_eq!(titles(&snap.menus), vec!["Main Menu", "Tools", "File"]);
    assert_eq!(render(&snap.menus[1].items), "Tool One_o Tool Two_t");
    assert!(!render(&snap.menus[2].items).contains("Delete"));
    assert_eq!(t.count_bus(":1.8"), 0, "no call on the other app");
    for node in [&wipe, &foreign_btn] {
        let err = s.client.click(&s.win, &item_id(node)).await.unwrap_err();
        assert!(matches!(err, Gtk3Error::UnknownItem(_)), "{err:?}");
    }
    assert!(t.done().is_empty());
}

#[tokio::test]
async fn focus_in_reads_again_and_keeps_learned_submenus() {
    let s = scene();
    let t = s.fake();
    s.client.menus(&s.win).await.unwrap();
    assert!(
        s.client
            .click(&s.win, &item_id(&s.zoom))
            .await
            .unwrap()
            .opened_submenu
    );
    t.item(&s.file, MENU_ITEM, "Close", ON, "c;<Alt>f:c;");
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_none());
    assert!(!render(&snap.menus[2].items).contains("Close"), "not yet");

    let snap = s.client.focus_in(&s.win).await.unwrap();
    assert!(snap.read.is_some());
    assert!(render(&snap.menus[2].items).ends_with("Close_c"));
    let main = render(&snap.menus[0].items);
    assert!(main.ends_with("Zoom_z(Zoom In_i Zoom Out_o)"), "{main}");
    // Cached as read: the next menu open refreshes states only.
    assert!(s.client.menus(&s.win).await.unwrap().read.is_none());
    s.client.click(&s.win, &item_id(&s.zoom_in)).await.unwrap();

    // A new bus connection: nothing carried, the opener is an item again.
    t.bump_generation();
    let snap = s.client.focus_in(&s.win).await.unwrap();
    assert!(render(&snap.menus[0].items).ends_with("--- Zoom_z"));
    assert_eq!(t.generation(), 2);
}

#[tokio::test]
async fn focus_in_failing_leaves_nothing_cached() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    let gone = WindowInfo {
        title: "Elsewhere".into(),
        ..s.win.clone()
    };
    s.fake().remove(&s.frame);
    let err = s.client.focus_in(&gone).await.unwrap_err();
    assert_eq!(err, Gtk3Error::Atspi(AtspiError::NoFrame));
    let err = s.client.focus_in(&s.win).await.unwrap_err();
    assert_eq!(err, Gtk3Error::Atspi(AtspiError::NoFrame));
}
