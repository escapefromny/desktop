//! A1-12: a whole operation has a budget, not only each call. The fakes
//! answer every call in 200 ms, inside the 250 ms per-call deadline, so
//! only the budget can cut the operation short.

use std::time::{Duration, Instant};

use super::fake::{FakeTree, ROLE_PANEL};
use super::gtk3_scene::scene;
use crate::atspi::gtk3::Gtk3Error;
use crate::atspi::{AtspiClient, AtspiError, Limits, Timeouts, WindowInfo};

/// Every call takes this long: a slow app that never misses a deadline.
const SLOW: Duration = Duration::from_millis(200);

/// A frame and 12 kept nodes (P0.6 apps keep a handful to a few dozen).
fn app() -> (AtspiClient<FakeTree>, WindowInfo) {
    let t = FakeTree::new();
    let a = t.app(":1.1", 100, "slow");
    let f = t.frame(&a, "/f", "Slow", &["win.open"]);
    for i in 0..12 {
        let name = format!("g{i}.x");
        t.node(
            &f,
            &format!("/n{i}"),
            ROLE_PANEL,
            "",
            Some(&[name.as_str()]),
        );
    }
    let win = WindowInfo {
        window_id: 1,
        pid: 100,
        app_id: String::new(),
        title: "Slow".into(),
    };
    (AtspiClient::with_tree(t, Limits::default()), win)
}

fn assert_within(took: Duration, from_ms: u64, to_ms: u64) {
    assert!(
        took >= Duration::from_millis(from_ms) && took < Duration::from_millis(to_ms),
        "{took:?}"
    );
}

#[test]
fn the_default_budgets() {
    let t = Timeouts::default();
    assert_eq!(t.menu_read, Duration::from_millis(250));
    assert_eq!(t.walk, Duration::from_secs(1));
}

/// The menu-open read gives up at 250 ms in all (it would take 13 calls,
/// 2.6 s); the entry is kept, and the next read is fine once the app is.
#[tokio::test]
async fn a_menu_open_read_of_a_slow_app_stops_at_its_250_ms_budget() {
    let (c, win) = app();
    let t = c.tree_for_tests();
    c.focus_in(&win).await.unwrap();
    t.delay_all(SLOW);
    let t0 = Instant::now();
    let err = c.actions(&win).await.unwrap_err();
    assert!(
        matches!(err, AtspiError::Timeout(ref m) if m.contains("menu-open read")),
        "{err:?}"
    );
    assert_within(t0.elapsed(), 240, 400);

    t.clear_delays();
    t.reset_counts();
    let snap = c.actions(&win).await.unwrap();
    assert!(snap.walk.is_none() && snap.has("g11.x"));
    assert_eq!(t.count("children"), 0, "no new walk");
}

/// Mapping and walking give up at 1 s in all (about 14 visits of 400 ms).
#[tokio::test]
async fn a_walk_of_a_slow_app_stops_at_its_1_s_budget() {
    let (c, win) = app();
    c.tree_for_tests().delay_all(SLOW);
    let t0 = Instant::now();
    let err = c.focus_in(&win).await.unwrap_err();
    assert!(
        matches!(err, AtspiError::Timeout(ref m) if m.contains("map and walk")),
        "{err:?}"
    );
    assert_within(t0.elapsed(), 990, 1200);
}

/// The lookup before a DoAction gives up at 1 s in all, and runs nothing.
#[tokio::test]
async fn an_activation_lookup_on_a_slow_app_stops_at_its_budget() {
    let (c, win) = app();
    let t = c.tree_for_tests();
    c.focus_in(&win).await.unwrap();
    t.delay_all(SLOW);
    let t0 = Instant::now();
    let err = c.activate(&win, "g11.x").await.unwrap_err();
    assert!(
        matches!(err, AtspiError::Timeout(ref m) if m.contains("lookup")),
        "{err:?}"
    );
    assert_within(t0.elapsed(), 990, 1200);
    assert!(t.done().is_empty());
}

/// G1 shares the path: its state refresh (one GetState per item) has the
/// menu-open budget, its read of the menus the walk budget.
#[tokio::test]
async fn gtk3_reads_of_a_slow_app_stop_at_their_budgets() {
    let s = scene();
    let t = s.client.tree_for_tests();
    s.client.menus(&s.win).await.unwrap();
    t.delay_all(SLOW);
    let t0 = Instant::now();
    let r = s.client.menus(&s.win).await;
    assert!(
        matches!(r, Err(Gtk3Error::Atspi(AtspiError::Timeout(ref m))) if m.contains("menu-open")),
        "{r:?}"
    );
    assert_within(t0.elapsed(), 240, 400);

    let t0 = Instant::now();
    let r = s.client.focus_in(&s.win).await;
    assert!(
        matches!(r, Err(Gtk3Error::Atspi(AtspiError::Timeout(ref m))) if m.contains("map and read")),
        "{r:?}"
    );
    assert_within(t0.elapsed(), 990, 1200);
}
