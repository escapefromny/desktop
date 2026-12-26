//! Review A1-10: `focus_in` may walk before GTK has marked the window
//! active and its focus widget FOCUSED; it waits for that (bounded by
//! `Timeouts::focus_wait`) before capturing "no focus".

use std::time::{Duration, Instant};

use super::focus_moves::{setup, Win};
use crate::atspi::{Timeouts, STATE_ACTIVE, STATE_FOCUSED};

#[test]
fn the_default_focus_wait_covers_the_overview_closing() {
    assert_eq!(Timeouts::default().focus_wait, Duration::from_secs(1));
}

fn with_focus_wait(w: Win, ms: u64) -> Win {
    let client = w.client.with_timeouts(Timeouts {
        active_wait: Duration::from_millis(100),
        focus_wait: Duration::from_millis(ms),
        ..Timeouts::default()
    });
    Win { client, ..w }
}

/// The window as the shell's focus change finds it: not yet active, so
/// GTK reports nothing FOCUSED.
fn not_yet_active(w: &Win) {
    w.t().set_state(&w.frame, 0);
    w.t().set_state(&w.text, 0);
}

/// The keyboard reaches GTK 60 ms after focus_in started.
#[tokio::test]
async fn a_focus_that_arrives_just_after_the_walk_is_captured() {
    let w = setup();
    not_yet_active(&w);
    let t0 = Instant::now();
    let (snap, ()) = tokio::join!(w.client.focus_in(&w.win), async {
        async_io::Timer::after(Duration::from_millis(60)).await;
        w.t().set_state(&w.frame, STATE_ACTIVE);
        w.t().set_state(&w.text, STATE_FOCUSED);
    });
    let snap = snap.unwrap();
    assert!(
        t0.elapsed() < Duration::from_millis(200),
        "{:?}",
        t0.elapsed()
    );
    assert_eq!(snap.focus, Some(w.text.clone()));
    let at = |name: &str| {
        snap.actions
            .get(name)
            .map(|l| snap.nodes[l.node].node.clone())
    };
    assert_eq!(at("selection.select-all"), Some(w.text.clone()));
    assert_eq!(at("text.undo"), Some(w.text.clone()));
    // The capture stands for the menu-open read while the window is
    // inactive again (snake's menu holds the keyboard).
    not_yet_active(&w);
    let snap = w.client.actions(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()));
    assert!(snap.has("selection.select-all"));
}

/// A window that does not become active: focus_in gives up after
/// `focus_wait` and captures no focus, as before.
#[tokio::test]
async fn a_window_that_stays_inactive_costs_at_most_the_focus_wait() {
    let w = with_focus_wait(setup(), 200);
    not_yet_active(&w);
    let t0 = Instant::now();
    let snap = w.client.focus_in(&w.win).await.unwrap();
    let took = t0.elapsed();
    assert!(
        took >= Duration::from_millis(200) && took < Duration::from_millis(400),
        "{took:?}"
    );
    assert_eq!(snap.focus, None);
    assert!(!snap.has("selection.select-all") && snap.has("win.ping"));
}

/// Active but nothing kept is focused yet: checked again at once (one
/// GetState on the frame, one per kept node), no waiting.
#[tokio::test]
async fn an_active_window_with_no_focus_yet_is_checked_again_at_once() {
    let w = setup();
    w.t().set_state(&w.text, 0);
    let t0 = Instant::now();
    let snap = w.client.focus_in(&w.win).await.unwrap();
    assert!(t0.elapsed() < Duration::from_millis(100));
    assert_eq!(snap.focus, None);
}

/// The usual case: the walk saw the focus; no extra call.
#[tokio::test]
async fn a_walk_that_saw_the_focus_does_not_wait() {
    let w = setup();
    let snap = w.client.focus_in(&w.win).await.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()));
    let walk_states = snap.walk.unwrap().visited;
    assert_eq!(w.t().count("state"), walk_states, "only the walk's");
}

/// While focus_in waits, the window's slot is free: a menu-open read and
/// a window action run at once (on the walk's capture), and focus_in still
/// captures the focus when it comes.
#[tokio::test]
async fn the_wait_does_not_hold_up_other_calls_on_the_window() {
    let w = setup();
    not_yet_active(&w);
    let (focus_in, ()) = tokio::join!(w.client.focus_in(&w.win), async {
        async_io::Timer::after(Duration::from_millis(30)).await;
        let t0 = Instant::now();
        let snap = w.client.actions(&w.win).await.unwrap();
        assert!(!snap.has("selection.select-all"), "not captured yet");
        w.client.activate(&w.win, "win.ping").await.unwrap();
        assert!(
            t0.elapsed() < Duration::from_millis(50),
            "{:?}",
            t0.elapsed()
        );
        async_io::Timer::after(Duration::from_millis(100)).await;
        w.t().set_state(&w.frame, STATE_ACTIVE);
        w.t().set_state(&w.text, STATE_FOCUSED);
    });
    let snap = focus_in.unwrap();
    assert_eq!(snap.focus, Some(w.text.clone()));
    assert!(snap.has("selection.select-all") && snap.walk.is_some());
}
