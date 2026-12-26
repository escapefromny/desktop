//! G1-3: the back button G1 clicks on its own, after a click switched a
//! popover's page, must be GTK's: labelled like the opener. Otherwise
//! nothing is clicked and the entry is dropped.

use super::gtk3_fake::*;
use super::gtk3_scene::scene;
use crate::atspi::gtk3::{item_id, Gtk3MenuClient};
use crate::atspi::{CallError, Limits, WindowInfo};

#[tokio::test]
async fn a_first_button_labelled_otherwise_is_never_clicked() {
    for label in ["Delete Everything", "", "  "] {
        let s = scene();
        s.client.menus(&s.win).await.unwrap();
        s.fake().set_name(&s.zoom_back, label);
        let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
        assert!(!done.opened_submenu, "{label:?}");
        let t = s.fake();
        assert_eq!(
            t.done(),
            vec![(s.zoom.clone(), 0)],
            "{label:?}: only the user's click"
        );
        assert_eq!(t.count_on("do_action", &s.zoom_back), 0);
        assert_eq!(
            t.children_of(&s.stack),
            vec![s.zoom_page.clone()],
            "left as is"
        );
        // The entry was dropped (not learned): the next call reads, and
        // skips the popover while it is on another page.
        let snap = s.client.menus(&s.win).await.unwrap();
        let stats = snap.read.expect("read again");
        assert_eq!(stats.popovers_navigated, 1, "{label:?}");
    }
}

#[tokio::test]
async fn the_back_button_matching_the_opener_is_clicked() {
    // The scene's back button is labelled "Zoom", like its opener; padding
    // does not matter.
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake().set_name(&s.zoom_back, " Zoom ");
    let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    assert!(done.opened_submenu);
    assert_eq!(
        s.fake().done(),
        vec![(s.zoom.clone(), 0), (s.zoom_back.clone(), 0)]
    );
    assert_eq!(s.fake().children_of(&s.stack), vec![s.page.clone()]);
}

#[tokio::test]
async fn an_unreadable_back_label_clicks_nothing() {
    let s = scene();
    s.client.menus(&s.win).await.unwrap();
    s.fake()
        .fail("name", &s.zoom_back, CallError::Gone("gone".into()));
    let done = s.client.click(&s.win, &item_id(&s.zoom)).await.unwrap();
    assert!(!done.opened_submenu);
    assert_eq!(s.fake().done(), vec![(s.zoom.clone(), 0)]);
}

/// The review's case: a plain popover shaped like a stack (Box > Box >
/// buttons) whose app swaps the inner box after a click, as for a
/// confirmation step. The new box's first button is the app's, not GTK's.
#[tokio::test]
async fn a_popover_that_swaps_its_content_gets_no_click_of_ours() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let (header, _) = t.window_bars(&frame);
    let btn = t.item(&header, TOGGLE_BUTTON, "Trash", ON, "");
    let pop = t.add(&frame, PANEL, "", ON);
    t.popup_for(&pop, &btn);
    let outer = t.add(&pop, PANEL, "", ON);
    let inner = t.add(&outer, FILLER, "", ON);
    let sec = t.add(&inner, FILLER, "", ON);
    let empty = t.item(&sec, PUSH_BUTTON, "Empty Trash", ON, "");
    t.item(&sec, PUSH_BUTTON, "Restore All", ON, "");
    let confirm = t.add(&outer, FILLER, "", ON);
    let really = t.item(&confirm, PUSH_BUTTON, "Really Empty", ON, "");
    t.item(&confirm, PUSH_BUTTON, "Keep", ON, "");
    t.detach(&confirm);
    t.effect(&empty, &outer, vec![confirm.clone()]);
    let c = Gtk3MenuClient::with_tree(t, Limits::default());
    let win = WindowInfo {
        window_id: 1,
        pid: 5,
        app_id: String::new(),
        title: "W".into(),
    };
    let snap = c.menus(&win).await.unwrap();
    assert_eq!(snap.menus.len(), 1, "read as a paged popover");
    let done = c.click(&win, &item_id(&empty)).await.unwrap();
    assert!(!done.opened_submenu);
    let t = c.tree_for_tests();
    assert_eq!(t.done(), vec![(empty, 0)]);
    assert_eq!(t.count_on("do_action", &really), 0);
}
