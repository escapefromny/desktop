//! B1-13 (R4-2): a focus of a cached window is answered from the cached
//! nodes, and `rewalk` then walks it again, off the answer, and replaces
//! the entry.

use std::time::{Duration, Instant};

use super::fake::ROLE_PANEL;
use super::focus_moves::{setup, Win};
use crate::atspi::{CallError, STATE_ACTIVE, STATE_FOCUSED};

/// Snake's menu (or a shell surface) has the keyboard: the window is not
/// active, and GTK reports nothing FOCUSED.
fn inactive(w: &Win) {
    w.t().set_state(&w.frame, 0);
    w.t().set_state(&w.text, 0);
}

fn active(w: &Win) {
    w.t().set_state(&w.frame, STATE_ACTIVE);
    w.t().set_state(&w.text, STATE_FOCUSED);
}

#[tokio::test]
async fn a_first_focus_walks_and_a_refocus_reads_the_cached_nodes() {
    let w = setup();
    let first = w.client.focus_in(&w.win).await.unwrap();
    assert!(first.walk.is_some(), "the first focus walks");
    w.t().reset_counts();
    let again = w.client.focus_in(&w.win).await.unwrap();
    assert!(again.walk.is_none(), "answered from the cache");
    assert_eq!(w.t().count("children"), 0, "no walk");
    assert_eq!(
        w.t().count("actions"),
        first.nodes.len(),
        "one GetActions per cached node"
    );
    assert_eq!(
        (again.actions.clone(), again.focus.clone()),
        (first.actions, first.focus)
    );
}

/// A1-6 and B1-13: a node created after the walk (a new tab) is not seen
/// by the answer to the next focus, which reads the cached nodes, but the
/// walk after it finds it, and the reads from then on see it.
#[tokio::test]
async fn the_walk_after_a_refocus_finds_new_nodes_and_replaces_the_entry() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t()
        .node(&w.frame, "/tab2", ROLE_PANEL, "", Some(&["tab.reload"]));
    let answer = w.client.focus_in(&w.win).await.unwrap();
    assert!(answer.walk.is_none() && !answer.has("tab.reload"));
    let walked = w.client.rewalk(&w.win).await.unwrap();
    assert!(walked.walk.is_some() && walked.has("tab.reload"));
    assert_eq!(walked.focus, Some(w.text.clone()), "captured by the walk");
    w.t().reset_counts();
    let read = w.client.actions(&w.win).await.unwrap();
    assert!(read.walk.is_none() && read.has("tab.reload"));
    assert_eq!(w.t().count("children"), 0);
    assert!(
        read.has("selection.select-all"),
        "the focus chain holds in the new entry"
    );
    w.client.activate(&w.win, "tab.reload").await.unwrap();
}

/// A cached node that went away: the read walks again itself, and the
/// focus is answered by that walk (no second walk needed after it).
#[tokio::test]
async fn a_refocus_whose_cached_node_went_away_walks() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().remove(&w.find);
    let snap = w.client.focus_in(&w.win).await.unwrap();
    assert!(snap.walk.is_some() && !snap.has("page.find"));
    assert_eq!(snap.focus, Some(w.text.clone()));
}

/// A cached read that fails in a way the read itself does not walk after
/// (a timeout, a broken connection): the entry is dropped and the window
/// walked, as every focus did before.
#[tokio::test]
async fn a_refocus_whose_cached_read_fails_drops_the_entry_and_walks() {
    for err in [
        CallError::Timeout("GetActions".into()),
        CallError::Transport("gone".into()),
    ] {
        let w = setup();
        w.client.focus_in(&w.win).await.unwrap();
        w.t().script("actions", &w.text, vec![Some(err.clone())]);
        w.t().reset_counts();
        let snap = w.client.focus_in(&w.win).await.unwrap();
        assert!(snap.walk.is_some(), "{err:?}");
        assert!(w.t().count("children") > 0, "{err:?}");
        assert!(
            snap.has("text.undo") && snap.focus == Some(w.text.clone()),
            "{err:?}: {snap:?}"
        );
    }
}

/// A1-10 holds for a focus answered from the cache: the window is not
/// active yet, so the answer waits for it and captures the focus then.
#[tokio::test]
async fn a_refocus_waits_for_the_window_to_be_active() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    inactive(&w);
    w.client.actions(&w.win).await.unwrap();
    // The focus moved meanwhile, to the search field.
    let (snap, ()) = tokio::join!(w.client.focus_in(&w.win), async {
        async_io::Timer::after(Duration::from_millis(60)).await;
        w.t().set_state(&w.frame, STATE_ACTIVE);
        w.t().set_state(&w.find, STATE_FOCUSED);
    });
    let snap = snap.unwrap();
    assert!(snap.walk.is_none());
    assert_eq!(snap.focus, Some(w.find.clone()));
    assert!(snap.has("page.find") && !snap.has("text.undo"));
}

/// The walk does not hold the window: a menu-open read and an activation
/// meanwhile run at once, on the cached entry, and see the new entry only
/// once the walk is done.
#[tokio::test]
async fn the_walk_does_not_hold_up_reads_or_activations() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t()
        .node(&w.frame, "/tab2", ROLE_PANEL, "", Some(&["tab.reload"]));
    w.t().delay("children", &w.pane, Duration::from_millis(150));
    let (walked, ()) = tokio::join!(w.client.rewalk(&w.win), async {
        async_io::Timer::after(Duration::from_millis(30)).await;
        let t0 = Instant::now();
        let read = w.client.actions(&w.win).await.unwrap();
        assert!(
            !read.has("tab.reload") && read.walk.is_none(),
            "the cached entry"
        );
        w.client.activate(&w.win, "win.ping").await.unwrap();
        assert!(
            t0.elapsed() < Duration::from_millis(60),
            "{:?}",
            t0.elapsed()
        );
    });
    assert!(walked.unwrap().has("tab.reload"));
    assert!(w.client.actions(&w.win).await.unwrap().has("tab.reload"));
}

/// The walk saw the window inactive (snake's menu opened meanwhile): the
/// focus captured before stands, found again among the new nodes, as it
/// would for any read while the window is inactive.
#[tokio::test]
async fn a_walk_of_an_inactive_window_keeps_the_focus_captured_before() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    // A node before the text view in walk order: the indexes move.
    w.t()
        .node(&w.frame, "/a-tab", ROLE_PANEL, "", Some(&["tab.reload"]));
    inactive(&w);
    let walked = w.client.rewalk(&w.win).await.unwrap();
    assert_eq!(walked.focus, Some(w.text.clone()));
    let at = |name: &str| {
        walked
            .actions
            .get(name)
            .map(|l| walked.nodes[l.node].node.clone())
    };
    assert_eq!(at("selection.select-all"), Some(w.text.clone()));
    assert_eq!(at("text.undo"), Some(w.text.clone()));
    assert!(walked.has("tab.reload"));
    let read = w.client.actions(&w.win).await.unwrap();
    assert!(read.has("text.undo") && read.focus == Some(w.text.clone()));
    // Back active: the live focus decides again.
    active(&w);
    assert_eq!(
        w.client.actions(&w.win).await.unwrap().focus,
        Some(w.text.clone())
    );
}

/// ... unless the walk no longer has that node: no focus known, no widget
/// action offered.
#[tokio::test]
async fn a_walk_without_the_focused_node_knows_no_focus() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    inactive(&w);
    w.t().remove(&w.text);
    let walked = w.client.rewalk(&w.win).await.unwrap();
    assert_eq!(walked.focus, None);
    assert!(!walked.has("text.undo") && !walked.has("selection.select-all"));
    assert!(walked.has("win.ping"));
}

/// A walk that fails leaves the entry as it was; the next read uses it.
#[tokio::test]
async fn a_failed_walk_keeps_the_entry() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().script(
        "children",
        &w.frame,
        vec![Some(CallError::Timeout("GetChildren".into()))],
    );
    assert!(w.client.rewalk(&w.win).await.is_err());
    w.t().reset_counts();
    let read = w.client.actions(&w.win).await.unwrap();
    assert!(read.walk.is_none() && read.has("text.undo"));
    assert_eq!(w.t().count("children"), 0);
}

/// A window forgotten (closed) during the walk is not put back.
#[tokio::test]
async fn a_window_forgotten_during_the_walk_stays_forgotten() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().delay("children", &w.pane, Duration::from_millis(100));
    let (walked, ()) = tokio::join!(w.client.rewalk(&w.win), async {
        async_io::Timer::after(Duration::from_millis(20)).await;
        w.client.forget(w.win.pid, w.win.window_id).await;
    });
    walked.unwrap();
    w.t().clear_delays();
    assert!(
        w.client.actions(&w.win).await.unwrap().walk.is_some(),
        "walked again"
    );
}
