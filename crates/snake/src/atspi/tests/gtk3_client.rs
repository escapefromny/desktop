//! G1: the menu-open refresh, stale refs, and clicking.

use super::gtk3_fake::*;
use super::gtk3_scene::{render, scene};
use crate::atspi::gtk3::{item_id, state, Gtk3Error, ItemKind};
use crate::atspi::{AtspiError, CallError};

#[tokio::test]
async fn later_reads_only_refresh_states_and_see_live_changes() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    let t = s.fake();
    t.reset_counts();
    t.set_bits(&s.gated, ON);
    t.set_bits(&s.toolbar, ON);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_none());
    assert_eq!(t.count("children"), 0, "no walk");
    assert_eq!(t.count("name"), 0);
    assert_eq!(t.count("action_entries"), 0);
    // One GetState per item with a state (not separators or headings):
    // main 7, tools 2, file 5 (Recent and Recent One included).
    assert_eq!(snap.states_read, 14);
    assert_eq!(t.count("state"), 14);
    assert!(snap.menus[0].items[1].enabled, "Gated Thing enabled now");
    assert_eq!(
        render(&snap.menus[2].items),
        "New_n Open- --- Show Toolbar_to Recent_r(Recent One_o)"
    );
}

#[tokio::test]
async fn a_stale_node_drops_the_cache_and_reads_again_once() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake().remove(&s.recent_one);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_some(), "read again");
    assert_eq!(render(&snap.menus[2].items[4..]), "Recent_r()");
    // DEFUNCT counts as stale too.
    s.fake().set_bits(&s.poke, ON | state::DEFUNCT);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_some());
}

#[tokio::test]
async fn a_menu_that_fails_mid_read_is_skipped_and_the_rest_kept() {
    let s = scene();
    s.fake()
        .fail("state", &s.poke, CallError::NotSupported("gone".into()));
    let snap = s.client.menus(&s.win).await.unwrap();
    let titles: Vec<_> = snap.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(titles, vec!["Tools", "File"]);
    assert_eq!(snap.read.unwrap().menus_failed, 1);
}

#[tokio::test]
async fn transport_errors_are_bus_errors() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake()
        .fail("state", &s.poke, CallError::Transport("dropped".into()));
    let err = s.client.menus(&s.win).await.unwrap_err();
    assert_eq!(err, Gtk3Error::Atspi(AtspiError::Bus("dropped".into())));
    let err = s.client.click(&s.win, &item_id(&s.poke)).await.unwrap_err();
    assert_eq!(err, Gtk3Error::Atspi(AtspiError::Bus("dropped".into())));
}

#[tokio::test]
async fn the_first_connect_does_not_invalidate_the_first_read() {
    let s = scene();
    s.fake().lazy_connect();
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
    assert!(s.client.menus(&s.win).await.unwrap().read.is_none());
}

#[tokio::test]
async fn new_bus_generation_and_forget_read_again() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake().bump_generation();
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
    s.client.forget(s.win.pid, s.win.window_id).await;
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
    s.client.forget_pid(s.win.pid).await;
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
    assert!(s.client.menus(&s.win).await.unwrap().read.is_none());
}

#[tokio::test]
async fn click_finds_the_click_action_by_name() {
    let s = scene();
    let t = s.fake();
    t.set_actions(&s.poke, vec![("press", ""), ("Click", "<Alt>p")]);
    // Works without a prior menus() call (reads first).
    let done = s.client.click(&s.win, &item_id(&s.poke)).await.unwrap();
    assert_eq!(done.index, 1);
    assert_eq!(done.label, "Poke");
    assert!(!done.opened_submenu);
    assert_eq!(t.done(), vec![(s.poke.clone(), 1)]);
    // "activate" when there is no "click".
    t.set_actions(&s.new, vec![("expand", ""), ("activate", "")]);
    assert_eq!(
        s.client
            .click(&s.win, &item_id(&s.new))
            .await
            .unwrap()
            .index,
        1
    );
}

#[tokio::test]
async fn click_errors() {
    let s = scene();
    let t = s.fake();
    let click = |id: String| {
        let s = &s;
        async move { s.client.click(&s.win, &id).await.unwrap_err() }
    };
    assert!(matches!(
        click("a:win.open".into()).await,
        Gtk3Error::BadId(_)
    ));
    assert!(matches!(
        click("n:/nope".into()).await,
        Gtk3Error::UnknownItem(_)
    ));
    // Nodes outside the menus are never clicked, even real buttons.
    assert!(matches!(
        click(item_id(&s.main_btn)).await,
        Gtk3Error::UnknownItem(_)
    ));
    assert!(
        matches!(click(item_id(&s.file)).await, Gtk3Error::UnknownItem(_)),
        "a menu, not an item"
    );
    assert_eq!(
        click(item_id(&s.gated)).await,
        Gtk3Error::Disabled("Gated Thing".into())
    );
    t.set_bits(&s.poke, state::ENABLED);
    assert_eq!(
        click(item_id(&s.poke)).await,
        Gtk3Error::Disabled("Poke".into())
    );
    t.set_bits(&s.poke, ON);
    t.set_actions(&s.poke, vec![("press", "")]);
    assert_eq!(
        click(item_id(&s.poke)).await,
        Gtk3Error::NoClickAction("Poke".into())
    );
    t.set_actions(&s.poke, vec![("Click", "")]);
    t.answer_do_action(false);
    assert_eq!(
        click(item_id(&s.poke)).await,
        Gtk3Error::Refused("Poke".into())
    );
    assert!(t.done().is_empty(), "nothing ran");
}

#[tokio::test]
async fn submenus_separators_and_headings_are_not_clickable() {
    let s = scene();
    let snap = s.client.menus(&s.win).await.unwrap();
    let recent = &snap.menus[2].items[4];
    assert!(matches!(recent.kind, ItemKind::Submenu(_)));
    let sep = &snap.menus[2].items[2];
    let head = &snap.menus[0].items[4];
    for item in [recent, sep, head] {
        let err = s.client.click(&s.win, &item.id()).await.unwrap_err();
        assert!(matches!(err, Gtk3Error::NotAnItem(_)), "{item:?}");
    }
    assert!(s.fake().done().is_empty());
}

#[tokio::test]
async fn click_on_a_gone_node_drops_the_cache_and_never_guesses() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake().remove(&s.poke);
    let err = s.client.click(&s.win, &item_id(&s.poke)).await.unwrap_err();
    assert!(matches!(err, Gtk3Error::ItemGone(_)));
    assert!(s.fake().done().is_empty());
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
    let err = s.client.click(&s.win, &item_id(&s.poke)).await.unwrap_err();
    assert!(matches!(err, Gtk3Error::UnknownItem(_)));
}

#[tokio::test]
async fn clicking_a_popover_submenu_opener_learns_the_submenu_and_goes_back() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    assert!(done.opened_submenu);
    let t = s.fake();
    assert_eq!(
        t.children_of(&s.stack),
        vec![s.page.clone()],
        "back on main"
    );
    assert_eq!(
        t.done(),
        vec![(s.zoom.clone(), 0), (s.zoom_back.clone(), 0)]
    );
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_none(), "cache kept");
    let main = render(&snap.menus[0].items);
    assert!(main.ends_with("--- Zoom_z(Zoom In_i Zoom Out_o)"), "{main}");
    // Its items are clickable; the opener no longer is.
    let done = s.client.click(&s.win, &item_id(&s.zoom_in)).await.unwrap();
    assert!(!done.opened_submenu);
    let err = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap_err();
    assert!(matches!(err, Gtk3Error::NotAnItem(_)));
}

#[tokio::test]
async fn a_failed_go_back_drops_the_cache() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake().set_actions(&s.zoom_back, vec![("press", "")]);
    let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    assert!(done.opened_submenu);
    let snap = s.client.menus(&s.win).await.unwrap();
    assert!(snap.read.is_some(), "read again");
    assert_eq!(
        snap.read.unwrap().popovers_navigated,
        1,
        "skipped while on the submenu"
    );
}

#[tokio::test]
async fn plain_items_cost_one_extra_children_call_after_the_click() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    let t = s.fake();
    t.reset_counts();
    s.client.click(&s.win, &item_id(&s.poke)).await.unwrap();
    assert_eq!(t.count("children"), 1, "the stack's page check");
    assert_eq!(t.count("state"), 1);
    assert_eq!(t.count("action_entries"), 1);
    assert_eq!(t.count("do_action"), 1);
    t.reset_counts();
    s.client.click(&s.win, &item_id(&s.new)).await.unwrap();
    assert_eq!(t.count("children"), 0, "menu bar items: no page check");
}

#[tokio::test]
async fn a_bus_error_after_a_successful_click_is_not_an_error() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake()
        .fail("children", &s.stack, CallError::Transport("dropped".into()));
    let done = s.client.click(&s.win, &item_id(&s.poke)).await.unwrap();
    assert!(!done.opened_submenu);
    assert_eq!(s.fake().done().len(), 1, "ran once");
    // The cache was dropped: the next read starts fresh.
    s.fake().clear_fail();
    assert!(s.client.menus(&s.win).await.unwrap().read.is_some());
}
