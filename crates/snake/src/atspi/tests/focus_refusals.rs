//! Findings A1-11: a widget-scoped action the read offered but activation
//! will not send, because the window lacks the keyboard or the focus
//! moved, is `NotOnFocus` (the integrator sends the item's keystroke);
//! one that is simply not listed where it would run is `ActionAbsent`
//! (the item is disabled).

use super::focus_moves::{setup, Win};
use crate::atspi::{AtspiError, FocusRefusal, STATE_ACTIVE, STATE_FOCUSED};

fn not_on_focus(action: &str, why: FocusRefusal) -> AtspiError {
    AtspiError::NotOnFocus {
        action: action.into(),
        why,
    }
}

/// snake's menu takes the keyboard: GTK clears ACTIVE and FOCUSED.
fn menu_open(w: &Win) {
    w.t().set_state(&w.frame, 0);
    w.t().set_state(&w.text, 0);
}

/// The review's scenario: the read offered text.undo on the text view
/// (stale capture while the window was inactive); by the click the focus
/// is in the search field, whose chain does not list it.
#[tokio::test]
async fn an_action_offered_before_the_focus_moved_is_not_on_focus() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    menu_open(&w);
    let snap = w.client.actions(&w.win).await.unwrap();
    assert!(snap.has("text.undo"), "offered on the stale capture");
    w.t().set_state(&w.frame, STATE_ACTIVE);
    w.t().set_state(&w.find, STATE_FOCUSED);
    let err = w.client.activate(&w.win, "text.undo").await.unwrap_err();
    assert_eq!(err, not_on_focus("text.undo", FocusRefusal::FocusMoved));
    assert!(w.t().done().is_empty());
    // A widget action the new chain does list still runs there.
    let done = w
        .client
        .activate(&w.win, "selection.select-all")
        .await
        .unwrap();
    assert_eq!(done.node, w.pane);
}

/// The focus moved to a widget that is not a kept node (nothing focused
/// that lists actions): the same.
#[tokio::test]
async fn a_focus_moved_off_every_kept_node_is_not_on_focus() {
    let w = setup();
    let entry = w.t().node(&w.frame, "/entry", 61, "", Some(&["activate"]));
    w.client.focus_in(&w.win).await.unwrap();
    menu_open(&w);
    assert!(w.client.actions(&w.win).await.unwrap().has("text.undo"));
    w.t().set_state(&w.frame, STATE_ACTIVE);
    w.t().set_state(&entry, STATE_FOCUSED);
    let err = w
        .client
        .activate(&w.win, "selection.select-all")
        .await
        .unwrap_err();
    assert_eq!(
        err,
        not_on_focus("selection.select-all", FocusRefusal::FocusMoved)
    );
    assert!(w.t().done().is_empty());
}

/// The keyboard does not come back within `active_wait`.
#[tokio::test]
async fn a_window_without_the_keyboard_is_not_on_focus() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    menu_open(&w);
    let err = w.client.activate(&w.win, "text.undo").await.unwrap_err();
    assert_eq!(err, not_on_focus("text.undo", FocusRefusal::WindowInactive));
    assert!(w.t().done().is_empty());
}

/// The focus did not move and the focused widget no longer lists the
/// action (nothing to undo): disabled, `ActionAbsent`, no keystroke.
#[tokio::test]
async fn an_action_the_unmoved_focus_no_longer_lists_is_absent() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().set_actions(&w.text, &["selection.select-all"]);
    let err = w.client.activate(&w.win, "text.undo").await.unwrap_err();
    assert_eq!(err, AtspiError::ActionAbsent("text.undo".into()));
    // After a stale read too: the window comes back with the same focus.
    menu_open(&w);
    w.client.actions(&w.win).await.unwrap();
    w.t().set_state(&w.frame, STATE_ACTIVE);
    w.t().set_state(&w.text, STATE_FOCUSED);
    let err = w.client.activate(&w.win, "text.undo").await.unwrap_err();
    assert_eq!(err, AtspiError::ActionAbsent("text.undo".into()));
    // Window actions are never NotOnFocus.
    let err = w.client.activate(&w.win, "win.nothing").await.unwrap_err();
    assert_eq!(err, AtspiError::ActionAbsent("win.nothing".into()));
    assert!(w.t().done().is_empty());
}

#[test]
fn not_on_focus_reads_clearly() {
    assert_eq!(
        not_on_focus("text.undo", FocusRefusal::WindowInactive).to_string(),
        "text.undo needs the window to have the keyboard, and it does not"
    );
    assert_eq!(
        not_on_focus("text.undo", FocusRefusal::FocusMoved).to_string(),
        "text.undo is not offered where the focus is now (it moved)"
    );
}
