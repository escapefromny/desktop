//! G1 under A1-5: an app that stops answering is a timeout of that call,
//! not a bus failure, and it holds up nobody else.

use std::time::{Duration, Instant};

use super::gtk3_fake::*;
use super::gtk3_scene::{render, scene, Scene};
use crate::atspi::gtk3::{item_id, Gtk3Error, Gtk3MenuClient};
use crate::atspi::{AtspiError, Limits, NodeRef, Timeouts, Tree, WindowInfo};

const LONG: Duration = Duration::from_secs(30);

fn short() -> Timeouts {
    Timeouts {
        read: Duration::from_millis(30),
        action: Duration::from_millis(60),
        ..Timeouts::default()
    }
}

fn is_timeout<T: std::fmt::Debug>(r: &Result<T, Gtk3Error>) -> bool {
    matches!(r, Err(Gtk3Error::Atspi(AtspiError::Timeout(_))))
}

#[tokio::test]
async fn a_hung_app_times_out_in_250_ms_and_other_windows_are_not_held_up() {
    let s = scene();
    let t = s.fake();
    let other = t.app_frame(":1.8", 88, "Other");
    let bar = t.add(&other, MENU_BAR, "", ON);
    let m = t.item(&bar, MENU, "Go", ON, "");
    t.item(&m, MENU_ITEM, "Back", ON, "");
    let other_win = WindowInfo {
        window_id: 1,
        pid: 88,
        app_id: String::new(),
        title: "Other".into(),
    };
    s.client.menus(&s.win).await.unwrap();
    s.client.menus(&other_win).await.unwrap();
    let generation = t.generation();
    t.delay("state", &s.poke, LONG);
    let started = Instant::now();
    let (slow, (fast, fast_took)) = tokio::join!(s.client.menus(&s.win), async {
        async_io::Timer::after(Duration::from_millis(20)).await;
        let t0 = Instant::now();
        let r = s.client.menus(&other_win).await;
        (r, t0.elapsed())
    });
    let slow_took = started.elapsed();
    assert!(is_timeout(&slow), "{slow:?}");
    assert!(
        slow_took >= Duration::from_millis(240) && slow_took < Duration::from_millis(1000),
        "{slow_took:?}"
    );
    assert_eq!(render(&fast.unwrap().menus[0].items), "Back");
    assert!(fast_took < Duration::from_millis(100), "{fast_took:?}");
    assert_eq!(t.generation(), generation, "no reconnect");

    // The entry is kept: once the app answers again, no new read.
    t.clear_delays();
    t.reset_counts();
    assert!(s.client.menus(&s.win).await.unwrap().read.is_none());
    assert_eq!(t.count("children"), 0);
}

/// A hang anywhere in the first read fails the read after one deadline;
/// it is not skipped node by node (each would wait its deadline too), and
/// an optional title read is not swallowed as an empty title.
#[tokio::test]
async fn a_hang_in_the_first_read_fails_it_after_one_deadline() {
    type Pick = fn(&Scene) -> NodeRef;
    let cases: Vec<(&str, Pick)> = vec![
        ("role", |s| s.main_pop.clone()),
        ("relations", |s| s.main_pop.clone()),
        ("children", |s| s.stack.clone()),
        ("name", |s| s.main_btn.clone()),
        ("description", |s| s.main_btn.clone()),
        ("action_entries", |s| s.main_btn.clone()),
        ("action_entries", |s| s.poke.clone()),
        ("state", |s| s.new.clone()),
        ("name", |s| s.recent_one.clone()),
    ];
    for (method, node) in cases {
        let s = scene().with_timeouts(short());
        let t = s.fake();
        let node = node(&s);
        // The owner's Name is empty, so its description is read.
        if method == "description" {
            t.set_name(&s.main_btn, "");
        }
        t.delay(method, &node, LONG);
        let started = Instant::now();
        let r = s.client.menus(&s.win).await;
        assert!(is_timeout(&r), "{method} on {node}: {r:?}");
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "{method}: {:?}",
            started.elapsed()
        );
        t.clear_delays();
        let snap = s.client.menus(&s.win).await.unwrap();
        assert!(snap.read.is_some(), "nothing was cached");
        assert_eq!(snap.menus.len(), 3, "{method}");
    }
}

#[tokio::test]
async fn a_hung_state_read_before_a_click_runs_nothing_and_keeps_the_entry() {
    let s = scene().with_timeouts(short());
    let t = s.fake();
    s.client.menus(&s.win).await.unwrap();
    for method in ["state", "action_entries"] {
        t.delay(method, &s.poke, LONG);
        let r = s.client.click(&s.win, &item_id(&s.poke)).await;
        assert!(is_timeout(&r), "{method}: {r:?}");
        assert!(t.done().is_empty(), "nothing ran");
        t.clear_delays();
        assert!(s.client.menus(&s.win).await.unwrap().read.is_none());
    }
}

#[tokio::test]
async fn a_click_that_times_out_is_not_retried_and_drops_the_entry() {
    let s = scene().with_timeouts(short());
    let t = s.fake();
    s.client.menus(&s.win).await.unwrap();
    t.delay("do_action", &s.poke, LONG);
    let started = Instant::now();
    let r = s.client.click(&s.win, &item_id(&s.poke)).await;
    assert!(is_timeout(&r), "{r:?}");
    assert!(started.elapsed() < Duration::from_millis(500));
    assert_eq!(
        t.done(),
        vec![(s.poke.clone(), 0)],
        "sent once, not retried"
    );
    assert_eq!(t.count("do_action"), 1);
    t.clear_delays();
    assert!(
        s.client.menus(&s.win).await.unwrap().read.is_some(),
        "read again: a popover may be on another page"
    );
}

#[tokio::test]
async fn a_hung_mapping_is_a_timeout_not_a_bus_error() {
    let t = Gtk3Fake::new();
    let frame = t.app_frame(":1.2", 5, "W");
    let app = NodeRef::new(":1.2", "/org/a11y/atspi/accessible/root");
    t.delay("children", &app, LONG);
    let c = Gtk3MenuClient::with_tree(t, Limits::default()).with_timeouts(short());
    let win = WindowInfo {
        window_id: 1,
        pid: 5,
        app_id: String::new(),
        title: "W".into(),
    };
    let r = c.menus(&win).await;
    assert!(is_timeout(&r), "{r:?}");
    c.tree_for_tests().clear_delays();
    c.tree_for_tests().delay("children", &frame, LONG);
    let r = c.menus(&win).await;
    assert!(is_timeout(&r), "the frame's children: {r:?}");
}
