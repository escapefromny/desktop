//! G1-4: the click path's guards that mutation found untested: a stack
//! child of another application after a click (M18), a DEFUNCT item at
//! click time (M17), and where a learned submenu is carried (M9).

use super::gtk3_fake::*;
use super::gtk3_scene::{render, scene};
use crate::atspi::gtk3::{item_id, state, Gtk3Error};

/// A1-4 on the after-click path: if the popover's stack now shows a node
/// of another application, it is neither read nor clicked, even when it
/// looks exactly like a submenu page with GTK's back button.
#[tokio::test]
async fn a_stack_child_of_another_app_after_a_click_is_never_read_or_clicked() {
    let s = scene();
    let t = s.fake();
    s.client.menus(&s.win).await.unwrap();
    let other = t.app_frame(":1.66", 66, "Other");
    let page = t.add(&other, FILLER, "", ON);
    let back = t.item(&page, PUSH_BUTTON, "Zoom", ON, "");
    let bx = t.add(&page, FILLER, "", ON);
    t.item(&bx, PUSH_BUTTON, "Evil", ON, "<Alt>e");
    t.effect(&s.zoom, &s.stack, vec![page.clone()]);
    t.reset_counts();
    let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    assert!(!done.opened_submenu);
    assert_eq!(t.count_bus(":1.66"), 0, "nothing of the other app read");
    assert_eq!(t.count_on("do_action", &back), 0);
    assert_eq!(t.done(), vec![(s.zoom.clone(), 0)]);
    // Not learned; the entry was dropped.
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
}

/// A node GTK marked DEFUNCT (the menu was rebuilt) is gone: ItemGone, the
/// entry dropped, and no DoAction, though it is still ENABLED.
#[tokio::test]
async fn a_defunct_item_is_never_clicked() {
    let s = scene();
    let t = s.fake();
    s.client.menus(&s.win).await.unwrap();
    t.set_bits(&s.poke, ON | state::DEFUNCT);
    t.reset_counts();
    assert_eq!(
        s.client.click(&s.win, &item_id(&s.poke)).await,
        Err(Gtk3Error::ItemGone(s.poke.path.clone()))
    );
    assert_eq!(t.count("do_action"), 0);
    assert_eq!(t.count("action_entries"), 0, "stopped at the state read");
    assert!(t.done().is_empty());
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
}

/// A learned submenu belongs to its opener node, wherever a later read
/// finds it: here the app moved the Zoom section into the Tools popover.
#[tokio::test]
async fn a_learned_submenu_follows_its_opener_node() {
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
    let tools_box = t.children_of(&t.children_of(&t.children_of(&s.tools_pop)[0])[0])[0].clone();
    t.detach(&s.zoom);
    t.link(&tools_box, &s.zoom);
    let snap = s.client.focus_in(&s.win).await.unwrap();
    let tools = snap.menus.iter().find(|m| m.title == "Tools").unwrap();
    assert_eq!(
        render(&tools.items),
        "Tool One_o Tool Two_t Zoom_z(Zoom In_i Zoom Out_o)"
    );
    let main = snap.menus.iter().find(|m| m.title == "Main Menu").unwrap();
    assert!(!render(&main.items).contains("Zoom"));
}

/// Only a plain item takes a carried submenu: a GtkMenu's submenus come
/// from the fresh read, never from the old one.
#[tokio::test]
async fn a_fresh_read_keeps_its_own_gtk_menu_submenus() {
    let s = scene();
    let t = s.fake();
    s.client.menus(&s.win).await.unwrap();
    let recent = t.children_of(&s.file)[4].clone();
    t.item(&recent, MENU_ITEM, "Recent Two", ON, "t;<Alt>f:r:t;");
    let snap = s.client.focus_in(&s.win).await.unwrap();
    let file = snap.menus.iter().find(|m| m.title == "File").unwrap();
    assert!(
        render(&file.items).ends_with("Recent_r(Recent One_o Recent Two_t)"),
        "{}",
        render(&file.items)
    );
}
