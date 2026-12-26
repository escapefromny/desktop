//! A1-1 through the client: widget-scoped actions run on the focused
//! widget (or an ancestor), never a sibling; the focus is captured at
//! focus_in and checked again on each read and activation.

use super::fake::{FakeTree, ROLE_PANEL};
use std::time::Duration;

use crate::atspi::{
    AtspiClient, AtspiError, FocusRefusal, Limits, NodeRef, Timeouts, WindowInfo, STATE_ACTIVE,
    STATE_FOCUSED,
};

const ROLE_LABEL: u32 = 29;
const ROLE_TEXT: u32 = 61;
const EDIT: &[&str] = &["clipboard.copy", "selection.select-all", "menu.popup"];

struct Win {
    client: AtspiClient<FakeTree>,
    frame: NodeRef,
    label: NodeRef,
    entry: NodeRef,
    text: NodeRef,
    win: WindowInfo,
}

/// The review's probe: a frame; a box holding a selectable label (first
/// in walk order), an entry (lists only "activate", as GTK's does) and a
/// focused text view.
fn setup() -> Win {
    let t = FakeTree::new();
    let app = t.app(":1.5", 42, "probe");
    let frame = t.frame(&app, "/f", "Probe", &["win.ping"]);
    let bx = t.node(&frame, "/box", ROLE_PANEL, "", None);
    let label = t.node(&bx, "/label", ROLE_LABEL, "label text", Some(EDIT));
    let entry = t.node(&bx, "/entry", ROLE_TEXT, "", Some(&["activate"]));
    let text = t.node(&bx, "/text", ROLE_TEXT, "", Some(EDIT));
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
        label,
        entry,
        text,
        win,
    }
}

impl Win {
    fn t(&self) -> &FakeTree {
        self.client.tree_for_tests()
    }
    fn node_of(&self, snap: &crate::atspi::ActionSnapshot, name: &str) -> Option<NodeRef> {
        snap.actions
            .get(name)
            .map(|l| snap.nodes[l.node].node.clone())
    }
    /// The window loses the keyboard (snake's menu, a shell surface).
    fn deactivate(&self) {
        self.t().set_state(&self.frame, 0);
        self.t().set_state(&self.text, 0);
    }
}

#[tokio::test]
async fn select_all_and_copy_reach_the_focused_text_view_only() {
    let w = setup();
    let snap = w.client.focus_in(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()));
    for name in EDIT {
        assert_eq!(w.node_of(&snap, name), Some(w.text.clone()), "{name}");
        assert!(
            snap.actions[*name].also_on.is_empty(),
            "the label is not a fallback"
        );
    }
    assert_eq!(w.node_of(&snap, "win.ping"), Some(w.frame.clone()));
    for name in ["selection.select-all", "clipboard.copy"] {
        let done = w.client.activate(&w.win, name).await.unwrap();
        assert_eq!(done.node, w.text);
    }
    assert!(w.t().done().iter().all(|(n, _)| *n == w.text));
}

/// GTK clears FOCUSED when the window loses the keyboard; the capture made
/// at focus_in stands for the menu-open read. Activation of a widget action
/// waits for the keyboard to come back (GTK ignores it before).
#[tokio::test]
async fn the_capture_stands_while_another_surface_has_the_keyboard() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.deactivate();
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()));
    assert_eq!(
        w.node_of(&snap, "selection.select-all"),
        Some(w.text.clone())
    );
    assert_eq!(
        w.client
            .activate(&w.win, "selection.select-all")
            .await
            .unwrap_err(),
        AtspiError::NotOnFocus {
            action: "selection.select-all".into(),
            why: FocusRefusal::WindowInactive,
        }
    );
    assert!(w.t().done().is_empty(), "not sent to an inactive window");
    // Window actions do not wait.
    w.client.activate(&w.win, "win.ping").await.unwrap();

    // The menu closes and the window gets the keyboard back meanwhile.
    let (done, ()) = tokio::join!(w.client.activate(&w.win, "selection.select-all"), async {
        async_io::Timer::after(Duration::from_millis(40)).await;
        w.t().set_state(&w.frame, STATE_ACTIVE);
        w.t().set_state(&w.text, STATE_FOCUSED);
    });
    assert_eq!(done.unwrap().node, w.text);
}

/// The gap of the read: the focus moved to the label just before the
/// window lost the keyboard, so the read still shows the text view. The
/// activation, made once the window is active again, sees the real focus.
#[tokio::test]
async fn activation_sees_a_focus_move_the_read_could_not() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.deactivate();
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()), "stale, as documented");
    w.t().set_state(&w.frame, STATE_ACTIVE);
    w.t().set_state(&w.label, STATE_FOCUSED);
    let done = w
        .client
        .activate(&w.win, "selection.select-all")
        .await
        .unwrap();
    assert_eq!(done.node, w.label);
}

/// The focus moved inside the active window to a widget that lists no
/// widget actions (GTK's Entry): nothing is offered and nothing runs, even
/// though the label still lists them.
#[tokio::test]
async fn focus_moved_to_an_entry_offers_no_widget_actions() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().set_state(&w.text, 0);
    w.t().set_state(&w.entry, STATE_FOCUSED);
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(snap.focus, None, "the entry is not a kept node");
    assert!(!snap.has("selection.select-all") && !snap.has("clipboard.copy"));
    assert!(snap.has("win.ping"));
    assert_eq!(
        w.client
            .activate(&w.win, "selection.select-all")
            .await
            .unwrap_err(),
        AtspiError::ActionAbsent("selection.select-all".into())
    );
    assert!(w.t().done().is_empty());
    // Then the window loses the keyboard: still nothing (no stale capture).
    w.deactivate();
    assert!(!w
        .client
        .actions(&w.win)
        .await
        .unwrap()
        .has("selection.select-all"));
}

#[tokio::test]
async fn focus_moved_to_the_label_follows_it() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().set_state(&w.text, 0);
    w.t().set_state(&w.label, STATE_FOCUSED);
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(
        w.node_of(&snap, "selection.select-all"),
        Some(w.label.clone())
    );
    let done = w.client.activate(&w.win, "clipboard.copy").await.unwrap();
    assert_eq!(done.node, w.label);
}

/// Walked while no node was focused (the window was not active yet), or
/// the captured node went away: widget actions are not offered.
#[tokio::test]
async fn no_known_focus_offers_no_widget_actions() {
    let w = setup();
    w.deactivate();
    let snap = w.client.focus_in(&w.win).await.unwrap();
    assert_eq!(snap.focus, None);
    assert!(!snap.has("selection.select-all"));
    assert!(w.client.activate(&w.win, "clipboard.copy").await.is_err());

    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.deactivate();
    w.t().remove(&w.text);
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(snap.focus, None);
    assert!(!snap.has("selection.select-all"));
    assert!(w.t().done().is_empty());
}

/// The check costs two GetState calls on a read while the capture holds.
#[tokio::test]
async fn the_check_on_read_is_two_state_calls() {
    let w = setup();
    w.client.focus_in(&w.win).await.unwrap();
    w.t().reset_counts();
    w.client.actions(&w.win).await.unwrap();
    assert_eq!(w.t().count("state"), 2);
    assert_eq!(w.t().count("children"), 0);
}

/// After the window was seen inactive, a widget action waits
/// `Timeouts::settle` once the window is active again; a window that stayed
/// active does not wait.
#[tokio::test]
async fn a_widget_action_settles_after_the_keyboard_came_back() {
    let w = setup();
    let client = w.client;
    let w = Win {
        client: client.with_timeouts(Timeouts {
            active_wait: Duration::from_millis(500),
            settle: Duration::from_millis(150),
            ..Timeouts::default()
        }),
        ..w
    };
    w.client.focus_in(&w.win).await.unwrap();
    let t0 = std::time::Instant::now();
    w.client
        .activate(&w.win, "selection.select-all")
        .await
        .unwrap();
    assert!(
        t0.elapsed() < Duration::from_millis(100),
        "{:?}",
        t0.elapsed()
    );

    w.deactivate();
    w.client.actions(&w.win).await.unwrap();
    w.t().set_state(&w.frame, STATE_ACTIVE);
    w.t().set_state(&w.text, STATE_FOCUSED);
    let t0 = std::time::Instant::now();
    let done = w
        .client
        .activate(&w.win, "selection.select-all")
        .await
        .unwrap();
    assert_eq!(done.node, w.text);
    assert!(
        t0.elapsed() >= Duration::from_millis(150),
        "{:?}",
        t0.elapsed()
    );
    // Window actions never wait.
    w.deactivate();
    w.client.actions(&w.win).await.unwrap();
    let t0 = std::time::Instant::now();
    w.client.activate(&w.win, "win.ping").await.unwrap();
    assert!(t0.elapsed() < Duration::from_millis(100));
}
