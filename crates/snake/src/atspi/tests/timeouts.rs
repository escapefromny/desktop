//! A1-5: an app that stops answering is a failure of that app's call, not
//! of the bus, and it holds up nobody else.

use std::time::{Duration, Instant};

use super::fake::FakeTree;
use crate::atspi::{AtspiClient, AtspiError, Limits, NodeRef, Timeouts, Tree, WindowInfo};

const LONG: Duration = Duration::from_secs(30);

struct Two {
    client: AtspiClient<FakeTree>,
    slow_frame: NodeRef,
    slow: WindowInfo,
    fast: WindowInfo,
}

fn two_apps() -> Two {
    let t = FakeTree::new();
    let a = t.app(":1.1", 100, "slow");
    let slow_frame = t.frame(&a, "/f", "Slow", &["a.x"]);
    let b = t.app(":1.2", 200, "fast");
    t.frame(&b, "/f", "Fast", &["b.y"]);
    let win = |pid, title: &str| WindowInfo {
        window_id: 1,
        pid,
        app_id: String::new(),
        title: title.into(),
    };
    Two {
        client: AtspiClient::with_tree(t, Limits::default()),
        slow_frame,
        slow: win(100, "Slow"),
        fast: win(200, "Fast"),
    }
}

/// The menu-open budget of design.md S1-2, with the default deadlines.
#[tokio::test]
async fn a_hung_app_times_out_in_250_ms_and_other_windows_are_not_held_up() {
    let s = two_apps();
    let t = s.client.tree_for_tests();
    s.client.actions(&s.slow).await.unwrap();
    s.client.actions(&s.fast).await.unwrap();
    let generation = t.generation();
    t.delay("actions", &s.slow_frame, LONG);
    let started = Instant::now();
    let (slow, (fast, fast_took)) = tokio::join!(s.client.actions(&s.slow), async {
        async_io::Timer::after(Duration::from_millis(20)).await;
        let t0 = Instant::now();
        let r = s.client.actions(&s.fast).await;
        (r, t0.elapsed())
    });
    let slow_took = started.elapsed();
    assert!(matches!(slow, Err(AtspiError::Timeout(_))), "{slow:?}");
    assert!(
        slow_took >= Duration::from_millis(240) && slow_took < Duration::from_millis(1000),
        "{slow_took:?}"
    );
    assert!(fast.unwrap().has("b.y"));
    assert!(fast_took < Duration::from_millis(100), "{fast_took:?}");
    assert_eq!(t.generation(), generation, "no reconnect");

    // The entry is kept: once the app answers again, no new walk.
    t.clear_delays();
    t.reset_counts();
    let again = s.client.actions(&s.slow).await.unwrap();
    assert!(again.walk.is_none());
    assert_eq!(t.count("children"), 0);
}

#[tokio::test]
async fn activation_on_a_hung_app_times_out_without_running_or_retrying() {
    let s = two_apps().client_with(Timeouts {
        read: Duration::from_millis(30),
        action: Duration::from_millis(60),
        ..Timeouts::default()
    });
    let t = s.client.tree_for_tests();
    s.client.actions(&s.slow).await.unwrap();
    t.delay("actions", &s.slow_frame, LONG);
    let err = s.client.activate(&s.slow, "a.x").await.unwrap_err();
    assert!(matches!(err, AtspiError::Timeout(_)), "{err:?}");
    assert_eq!(t.count("do_action"), 0);

    // DoAction itself hangs: it may have run, so it is reported, not retried.
    t.clear_delays();
    t.delay("do_action", &s.slow_frame, LONG);
    let started = Instant::now();
    let err = s.client.activate(&s.slow, "a.x").await.unwrap_err();
    assert!(matches!(err, AtspiError::Timeout(_)), "{err:?}");
    assert!(started.elapsed() < Duration::from_millis(500));
    assert_eq!(t.count("do_action"), 1);
}

/// A walk on a hung app gives up at the first call that times out, not
/// after one deadline per node.
#[tokio::test]
async fn a_walk_into_a_hung_app_stops_at_the_first_timeout() {
    let s = two_apps().client_with(Timeouts {
        read: Duration::from_millis(30),
        action: Duration::from_millis(60),
        ..Timeouts::default()
    });
    let t = s.client.tree_for_tests();
    for i in 0..20 {
        let n = t.node(&s.slow_frame, &format!("/c{i}"), 39, "", Some(&["c.x"]));
        t.delay("interfaces", &n, LONG);
    }
    let started = Instant::now();
    let err = s.client.actions(&s.slow).await.unwrap_err();
    assert!(matches!(err, AtspiError::Timeout(_)), "{err:?}");
    assert!(
        started.elapsed() < Duration::from_millis(300),
        "{:?}",
        started.elapsed()
    );
    // Mapping an app whose root hangs is a timeout too, not "no frame".
    t.clear_delays();
    let root = NodeRef::new(":1.1", super::fake::ROOT);
    t.delay("children", &root, LONG);
    s.client.forget(100, 1).await;
    let err = s.client.frame(&s.slow).await.unwrap_err();
    assert!(matches!(err, AtspiError::Timeout(_)), "{err:?}");
}

impl Two {
    fn client_with(self, timeouts: Timeouts) -> Two {
        Two {
            client: self.client.with_timeouts(timeouts),
            ..self
        }
    }
}

/// zbus's own method timeout (`CALL_TIMEOUT`) is the app not answering,
/// not a broken connection (A1-5); other I/O errors are (review A1-14).
#[test]
fn a_zbus_method_timeout_is_classified_as_a_timeout() {
    use crate::atspi::classify;
    use crate::atspi::CallError;
    use std::io::{Error, ErrorKind};
    use std::sync::Arc;
    let io = |kind| zbus::Error::InputOutput(Arc::new(Error::new(kind, "x")));
    assert!(matches!(
        classify(io(ErrorKind::TimedOut)),
        CallError::Timeout(_)
    ));
    for kind in [ErrorKind::BrokenPipe, ErrorKind::ConnectionReset] {
        assert!(matches!(classify(io(kind)), CallError::Transport(_)));
    }
}
