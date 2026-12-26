use super::fake::{FakeTree, ROLE_PANEL};
use crate::atspi::{AtspiClient, Limits, NodeRef, WindowInfo, MAX_WINDOWS};

pub(super) struct Setup {
    pub client: AtspiClient<FakeTree>,
    pub frame: NodeRef,
    pub child: NodeRef,
    pub win: WindowInfo,
}

pub(super) fn setup() -> Setup {
    let t = FakeTree::new();
    let app = t.app(":1.5", 42, "fixture");
    let frame = t.frame(
        &app,
        "/f",
        "Fixture",
        &["win.open", "win.gated", "window.close"],
    );
    let panel = t.node(&frame, "/p", ROLE_PANEL, "", None);
    let child = t.node(
        &panel,
        "/p/c",
        ROLE_PANEL,
        "",
        Some(&["click", "child.poke"]),
    );
    let win = WindowInfo {
        window_id: 7,
        pid: 42,
        app_id: "org.example.Fixture".into(),
        title: "Fixture".into(),
    };
    Setup {
        client: AtspiClient::with_tree(t, Limits::default()),
        frame,
        child,
        win,
    }
}

pub(super) fn fake(s: &Setup) -> &FakeTree {
    s.client.tree_for_tests()
}

#[tokio::test]
async fn first_read_walks_then_only_cached_nodes_are_read() {
    let s = setup();
    let first = s.client.actions(&s.win).await.unwrap();
    let walk = first.walk.clone().expect("first call walks");
    assert_eq!(walk.action_nodes, 2);
    assert_eq!(first.read.nodes_read, 0);
    assert_eq!(
        first.actions.keys().cloned().collect::<Vec<_>>(),
        vec!["child.poke", "win.gated", "win.open", "window.close"]
    );
    assert_eq!(first.skipped, 1);
    assert_eq!(first.actions["child.poke"].node, 1);
    assert_eq!(first.actions["child.poke"].index, 1);
    assert_eq!(first.nodes[1].node, s.child);
    assert_eq!(first.nodes[1].depth, 2);

    fake(&s).reset_counts();
    let second = s.client.actions(&s.win).await.unwrap();
    assert!(second.walk.is_none());
    assert_eq!(second.read.nodes_read, 2);
    assert_eq!(fake(&s).count("actions"), 2);
    assert_eq!(
        fake(&s).count("children"),
        0,
        "no walk on the menu-open path"
    );
    assert_eq!(fake(&s).count("pid_of"), 0);
    assert_eq!(second.actions, first.actions);
}

#[tokio::test]
async fn the_read_is_live_presence_follows_enabled() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).set_actions(&s.frame, &["win.open", "window.close"]);
    let off = s.client.actions(&s.win).await.unwrap();
    assert!(!off.has("win.gated"));
    fake(&s).set_actions(&s.frame, &["win.gated", "win.open", "window.close"]);
    let on = s.client.actions(&s.win).await.unwrap();
    assert!(on.has("win.gated"));
    assert_eq!(on.actions["win.gated"].index, 0);
}

#[tokio::test]
async fn activate_uses_the_current_index_after_the_list_shifted() {
    let s = setup();
    let snap = s.client.actions(&s.win).await.unwrap();
    assert_eq!(snap.actions["window.close"].index, 2);
    // Two actions became enabled in front of it since the menu opened.
    fake(&s).set_actions(
        &s.frame,
        &[
            "win.new",
            "win.save",
            "win.open",
            "win.gated",
            "window.close",
        ],
    );
    let done = s.client.activate(&s.win, "window.close").await.unwrap();
    assert_eq!(done.index, 4);
    assert_eq!(fake(&s).done(), vec![(s.frame.clone(), 4)]);
}

#[tokio::test]
async fn activate_runs_a_descendant_action_on_its_node() {
    let s = setup();
    let done = s.client.activate(&s.win, "child.poke").await.unwrap();
    assert_eq!(done.node, s.child);
    assert_eq!(fake(&s).done(), vec![(s.child.clone(), 1)]);
}

#[tokio::test]
async fn activate_before_any_read_maps_and_walks() {
    let s = setup();
    s.client.activate(&s.win, "win.open").await.unwrap();
    assert_eq!(fake(&s).done(), vec![(s.frame.clone(), 0)]);
    assert!(fake(&s).count("children") > 0);
}

#[tokio::test]
async fn a_disabled_action_is_absent_and_never_guessed() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).set_actions(&s.frame, &["win.open", "window.close"]);
    let err = s.client.activate(&s.win, "win.gated").await.unwrap_err();
    assert_eq!(
        err,
        crate::atspi::AtspiError::ActionAbsent("win.gated".into())
    );
    let err = s.client.activate(&s.win, "click").await.unwrap_err();
    // A widget activation is not a menu action, even though the child lists it.
    assert_eq!(err, crate::atspi::AtspiError::ActionAbsent("click".into()));
    assert!(fake(&s).done().is_empty());
}

#[tokio::test]
async fn activate_finds_an_action_that_moved_to_another_cached_node() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).set_actions(&s.frame, &["win.open"]);
    fake(&s).set_actions(&s.child, &["window.close"]);
    let done = s.client.activate(&s.win, "window.close").await.unwrap();
    assert_eq!((done.node, done.index), (s.child.clone(), 0));
}

#[tokio::test]
async fn forget_drops_the_window_and_forces_a_new_walk() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    s.client.forget(42, 7).await;
    assert!(s.client.actions(&s.win).await.unwrap().walk.is_some());
    s.client.forget_pid(42).await;
    assert!(s.client.actions(&s.win).await.unwrap().walk.is_some());
    s.client.forget_pid(43).await;
    assert!(s.client.actions(&s.win).await.unwrap().walk.is_none());
}

#[tokio::test]
async fn a_new_bus_generation_drops_the_cache() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).bump_generation();
    assert!(s.client.actions(&s.win).await.unwrap().walk.is_some());
}

#[tokio::test]
async fn the_cache_keeps_the_most_recent_windows() {
    let s = setup();
    let mut wins = Vec::new();
    for id in 0..=MAX_WINDOWS as u32 {
        let w = WindowInfo {
            window_id: 100 + id,
            ..s.win.clone()
        };
        assert!(s.client.actions(&w).await.unwrap().walk.is_some());
        wins.push(w);
    }
    // The newest MAX_WINDOWS are cached; the first was evicted.
    assert!(s
        .client
        .actions(&wins[MAX_WINDOWS])
        .await
        .unwrap()
        .walk
        .is_none());
    assert!(s.client.actions(&wins[1]).await.unwrap().walk.is_none());
    assert!(s.client.actions(&wins[0]).await.unwrap().walk.is_some());
}

#[tokio::test]
async fn frame_returns_the_mapped_frame() {
    let s = setup();
    assert_eq!(s.client.frame(&s.win).await.unwrap(), s.frame);
}

/// K1 calls the client from zbus interface methods, whose futures must be
/// Send.
#[allow(dead_code)]
fn futures_are_send(c: &AtspiClient, w: &WindowInfo) {
    fn send<F: Send>(_: F) {}
    send(c.actions(w));
    send(c.focus_in(w));
    send(c.activate(w, "win.open"));
    send(c.frame(w));
    send(c.forget(1, 2));
}
