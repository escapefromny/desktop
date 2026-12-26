//! G1-6: a stale node met by the menu-open refresh makes `menus` read the
//! window again; popover submenus learned by a click survive that, as on
//! focus_in, except one that holds the stale node.

use super::gtk3_fake::*;
use super::gtk3_scene::{render, scene, Scene};
use crate::atspi::gtk3::{item_id, state, Gtk3Snapshot};

async fn learned() -> Scene {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    assert!(done.opened_submenu);
    s
}

fn menu(snap: &Gtk3Snapshot, title: &str) -> String {
    render(&snap.menus.iter().find(|m| m.title == title).unwrap().items)
}

#[tokio::test]
async fn learned_submenus_survive_a_stale_node_elsewhere() {
    // GTK rebuilt File's first section: New is DEFUNCT and gone.
    let s = learned().await;
    s.fake().set_bits(&s.new, ON | state::DEFUNCT);
    s.fake().detach(&s.new);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_some(), "read again");
    assert!(!menu(&snap, "File").contains("New"));
    let main = menu(&snap, "Main Menu");
    assert!(main.ends_with("Zoom_z(Zoom In_i Zoom Out_o)"), "{main}");
    // Cached: the next open only refreshes, and the learned items click.
    assert!(s.client.menus(&s.win).await.unwrap().read.is_none());
    s.client.click(&s.win, &item_id(&s.zoom_in)).await.unwrap();
}

#[tokio::test]
async fn a_node_gone_elsewhere_keeps_them_too() {
    let s = learned().await;
    s.fake().remove(&s.toolbar);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_some());
    let main = menu(&snap, "Main Menu");
    assert!(main.ends_with("Zoom_z(Zoom In_i Zoom Out_o)"), "{main}");
}

#[tokio::test]
async fn a_learned_submenu_holding_the_stale_node_is_not_carried() {
    for gone in [false, true] {
        let s = learned().await;
        if gone {
            s.fake().remove(&s.zoom_in);
        } else {
            s.fake().set_bits(&s.zoom_in, ON | state::DEFUNCT);
        }
        let snap = s.client.menus(&s.win).await.unwrap();
        assert!(snap.read.is_some(), "gone: {gone}");
        let main = menu(&snap, "Main Menu");
        assert!(main.ends_with("--- Zoom_z"), "gone: {gone}: {main}");
        // Not read again on every open: the stale items were left behind.
        let again = s.client.menus(&s.win).await.unwrap();
        assert!(again.read.is_none(), "gone: {gone}");
    }
}

/// Nested: a submenu learned inside a learned submenu. Only the opener
/// whose submenu holds the stale node becomes an item again; the outer
/// submenu is still carried.
#[tokio::test]
async fn only_the_innermost_learned_submenu_is_dropped() {
    let s = learned().await;
    let t = s.fake();
    let zb = t.children_of(&s.zoom_page)[1].clone();
    let more = t.item(&zb, PUSH_BUTTON, "More Zoom", ON, "<Alt>m");
    let more_page = t.add(&s.stack, FILLER, "", ON);
    let more_back = t.item(&more_page, PUSH_BUTTON, "More Zoom", ON, "");
    let mb = t.add(&more_page, FILLER, "", ON);
    let big = t.item(&mb, PUSH_BUTTON, "Zoom 200%", ON, "<Alt>2");
    t.detach(&more_page);
    t.effect(&more, &s.stack, vec![more_page.clone()]);
    t.effect(&more_back, &s.stack, vec![s.page.clone()]);
    // Learn Zoom again (it now has More Zoom), then More Zoom inside it.
    s.client.forget(s.win.pid, s.win.window_id).await;
    s.client.menus(&s.win).await.unwrap();
    s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    let done = s.client.click(&s.win, &item_id(&more)).await.unwrap();
    assert!(done.opened_submenu);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(
        menu(&snap, "Main Menu").ends_with("Zoom_z(Zoom In_i Zoom Out_o More Zoom_m(Zoom 200%_2))")
    );

    t.set_bits(&big, ON | state::DEFUNCT);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_some());
    let main = menu(&snap, "Main Menu");
    assert!(
        main.ends_with("Zoom_z(Zoom In_i Zoom Out_o More Zoom_m)"),
        "{main}"
    );
}
