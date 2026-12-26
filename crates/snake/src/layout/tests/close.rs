//! Close Window from an app's own close action (B1-7): one whose dialog
//! title calls it closing the window, never one titled for a tab or a
//! document (L1-2).

use std::sync::Arc;

use super::*;
use crate::accels::{AppKeys, Inputs};

fn with_table(actions: &[&str], shortcuts: Vec<Shortcut>, table: &[(&str, &str)]) -> LayoutInput {
    let inputs = Inputs {
        table: table
            .iter()
            .map(|(a, k)| (crate::accels::ActionRef::plain(a), k.to_string()))
            .collect(),
        dialog: shortcuts
            .iter()
            .map(|s| crate::accels::DialogItem {
                title: s.title.clone(),
                accel: s.accel.clone(),
                action: s.action.clone(),
            })
            .collect(),
        ..Default::default()
    };
    let mut i = input(listed(actions), shortcuts, vec![]);
    i.keys = Some(Arc::new(AppKeys::new(inputs)));
    i
}

#[test]
fn an_action_the_app_titles_close_window_is_close_window() {
    // Nautilus: "Close Window or Tab" names win.close-current-view.
    let shortcuts = mixed_shortcuts(&[("Close Window or Tab", "", "win.close-current-view")]);
    let i = input(
        listed(&["window.close", "win.close-current-view"]),
        shortcuts.clone(),
        vec![],
    );
    let close = item(&i, "Close Window");
    // Its key is set at runtime: none without the table (the frame adds
    // its own keystroke fallback when the item takes its place).
    assert_eq!(close.sources, [atspi("win.close-current-view")]);
    assert_eq!(close.accel, "");
    // With the table's key for it, the item shows that key.
    let t = with_table(
        &["window.close", "win.close-current-view"],
        shortcuts,
        &[("win.close-current-view", "<Primary>w")],
    );
    let close = item(&t, "Close Window");
    assert_eq!(
        (close.accel.as_str(), close.action_name()),
        ("<Primary>w", Some("win.close-current-view"))
    );
    assert_eq!(
        close.sources,
        [atspi("win.close-current-view"), keys("<Primary>w")]
    );
}

#[test]
fn a_close_titled_for_a_tab_or_a_document_is_not_close_window() {
    for title in [
        "Close Tab",
        "Close document",
        "Close",
        "Close Windows Later",
        "Closed Window",
    ] {
        let shortcuts = mixed_shortcuts(&[(title, "", "win.close-current-page")]);
        let i = input(
            listed(&["window.close", "win.close-current-page"]),
            shortcuts,
            vec![],
        );
        assert_eq!(
            item(&i, "Close Window").action_name(),
            Some("window.close"),
            "{title}"
        );
    }
    // Only the window scope, a `close-` name, and never a denied name.
    for action in [
        "page.close-current",
        "win.closer",
        "win.close-all",
        "win.close-other-pages",
    ] {
        let shortcuts = mixed_shortcuts(&[("Close Window", "", action)]);
        let i = input(listed(&["window.close", action]), shortcuts, vec![]);
        assert_eq!(
            item(&i, "Close Window").action_name(),
            Some("window.close"),
            "{action}"
        );
    }
}

#[test]
fn without_a_titled_close_gtk_windows_own_close_stays() {
    let i = input(
        listed(&["window.close", "win.close-current-view"]),
        vec![],
        vec![],
    );
    assert_eq!(item(&i, "Close Window").action_name(), Some("window.close"));
}
