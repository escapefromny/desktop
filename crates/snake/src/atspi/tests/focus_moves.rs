//! The focus moving inside a window after `focus_in` (review A1-13): the
//! new chain is the newly focused node and its kept ancestors.

use super::fake::{FakeTree, ROLE_PANEL};
use std::time::Duration;

use crate::atspi::{
    AtspiClient, Limits, NodeRef, Timeouts, WindowInfo, STATE_ACTIVE, STATE_FOCUSED,
};

const ROLE_TEXT: u32 = 61;

pub(super) struct Win {
    pub client: AtspiClient<FakeTree>,
    pub frame: NodeRef,
    /// Lists `selection.select-all` itself; an ancestor of `find`.
    pub pane: NodeRef,
    /// Lists only `page.find`.
    pub find: NodeRef,
    /// The text view, focused at the start; lists the Edit actions.
    pub text: NodeRef,
    pub win: WindowInfo,
}

/// A frame holding a pane (which lists `selection.select-all`) with a
/// search field inside it (which lists only `page.find`), and a text view
/// beside the pane, focused.
pub(super) fn setup() -> Win {
    let t = FakeTree::new();
    let app = t.app(":1.5", 42, "probe");
    let frame = t.frame(&app, "/f", "Probe", &["win.ping"]);
    let pane = t.node(
        &frame,
        "/pane",
        ROLE_PANEL,
        "",
        Some(&["selection.select-all"]),
    );
    let find = t.node(&pane, "/find", ROLE_TEXT, "", Some(&["page.find"]));
    let text = t.node(
        &frame,
        "/text",
        ROLE_TEXT,
        "",
        Some(&["selection.select-all", "text.undo"]),
    );
    t.set_state(&frame, STATE_ACTIVE);
    t.set_state(&text, STATE_FOCUSED);
    let win = WindowInfo {
        window_id: 1,
        pid: 42,
        app_id: String::new(),
        title: "Probe".into(),
    };
    Win {
        client: AtspiClient::with_tree(t, Limits::default()).with_timeouts(Timeouts {
            active_wait: Duration::from_millis(100),
            ..Timeouts::default()
        }),
        frame,
        pane,
        find,
        text,
        win,
    }
}

impl Win {
    pub fn t(&self) -> &FakeTree {
        self.client.tree_for_tests()
    }
    /// The focus moves inside the active window from the text view to `to`.
    pub fn move_focus(&self, to: &NodeRef) {
        self.t().set_state(&self.text, 0);
        self.t().set_state(to, STATE_FOCUSED);
    }
}

/// The rescan of `revalidate` keeps the new node's ancestors: an action
/// only the focused node's ancestor lists resolves there.
#[tokio::test]
async fn a_focus_move_keeps_the_new_nodes_ancestors() {
    let w = setup();
    let snap = w.client.focus_in(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()));
    w.move_focus(&w.find);
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.find.clone()));
    let at = |name: &str| {
        snap.actions
            .get(name)
            .map(|l| snap.nodes[l.node].node.clone())
    };
    assert_eq!(at("selection.select-all"), Some(w.pane.clone()));
    assert_eq!(at("page.find"), Some(w.find.clone()));
    assert_eq!(at("text.undo"), None, "the text view is not on the chain");
    let done = w
        .client
        .activate(&w.win, "selection.select-all")
        .await
        .unwrap();
    assert_eq!(done.node, w.pane);
    let _ = &w.frame;
}
