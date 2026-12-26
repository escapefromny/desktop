//! Review A1-10 against a real GTK4 window: `focus_in` called the moment
//! the keyboard is handed back (as the shell's focus change may reach
//! snake before GTK has the keyboard) still captures the focused widget.
//! Headless gnome-shell with a virtual keyboard, private buses. Opt-in:
//! `SNAKE_HEADLESS_TESTS=1 cargo test --test atspi_headless_focus_in -- --ignored --nocapture`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use std::time::{Duration, Instant};

use atspi::{AtspiClient, NodeRef, WindowInfo};
use atspi_support::keyboard::{Keyboard, ESCAPE, SUPER};
use atspi_support::{a11y, enabled, Display, Harness, APP_ID, TITLE};

/// Taps `key` until `ready` (3 tries, 2 s each).
fn tap_until(kb: &Keyboard, key: u32, mut ready: impl FnMut() -> bool) -> bool {
    for _ in 0..3 {
        kb.tap(key);
        if wait(Duration::from_secs(2), &mut ready) {
            return true;
        }
    }
    ready()
}

fn wait(limit: Duration, mut ready: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    ready()
}

#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn focus_in_straight_after_the_escape_tap_captures_the_focus() {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    let Some(mut h) = Harness::start(Display::Shell) else {
        return;
    };
    let kb = h.keyboard();
    let f = h.spawn_fixture("gtk4");
    let a11y_c = a11y::connect(&h.a11y_address).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let c = rt.block_on(async {
        let session = zbus::connection::Builder::address(h.session_address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        AtspiClient::new(session)
    });
    let w = WindowInfo {
        window_id: 1,
        pid: f.pid,
        app_id: APP_ID.into(),
        title: TITLE.into(),
    };
    assert!(tap_until(&kb, ESCAPE, || f.active()), "{:?}", f.lines());
    let frame = rt.block_on(c.frame(&w)).unwrap();
    let active = || {
        a11y::state(&a11y_c, &frame.bus_name, &frame.path)
            .is_ok_and(|s| s & a11y::STATE_ACTIVE != 0)
    };
    assert!(wait(Duration::from_secs(2), active));
    let focused = a11y::focused_under(&a11y_c, &frame.bus_name, &frame.path).unwrap();
    assert_eq!(focused.len(), 1, "GTK marks one node: {focused:?}");
    let text = NodeRef::new(focused[0].0.clone(), focused[0].1.clone());

    // The overview takes the keyboard; Escape hands it back, and focus_in
    // runs at once, with no wait for the window. A tap the shell drops
    // (the window never becomes active) is retried.
    let mut checked = false;
    for attempt in 1..=3 {
        assert!(tap_until(&kb, SUPER, || !active()), "overview never shown");
        let t0 = Instant::now();
        kb.tap(ESCAPE);
        let snap = rt.block_on(c.focus_in(&w)).unwrap();
        let took = t0.elapsed();
        if !wait(Duration::from_secs(2), active) {
            eprintln!("attempt {attempt}: the Escape tap was dropped; again");
            continue;
        }
        eprintln!(
            "attempt {attempt}: window active {:?} after the tap",
            t0.elapsed()
        );
        let at = snap.actions.get("selection.select-all");
        eprintln!(
            "attempt {attempt}: focus_in took {took:?}, captured {:?}, select-all on {:?}",
            snap.focus,
            at.map(|l| &snap.nodes[l.node].node)
        );
        assert_eq!(snap.focus, Some(text.clone()), "{snap:?}");
        assert_eq!(
            at.map(|l| snap.nodes[l.node].node.clone()),
            Some(text.clone())
        );
        checked = true;
        break;
    }
    assert!(checked, "the Escape tap never reached the shell");
    drop(c);
    drop(rt);
    h.shutdown().unwrap();
}
