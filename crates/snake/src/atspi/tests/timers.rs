//! A1-17: the deadlines run on async-io's timers, not tokio's. `within`
//! keeps the semantics of tokio's timeout (output first, the call dropped
//! on a timeout), and the client's deadlines work with no tokio runtime at
//! all, where tokio's timers would panic.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_lite::future::{self, block_on};

use super::fake::FakeTree;
use crate::atspi::deadline::{sleep, within};
use crate::atspi::{AtspiClient, AtspiError, Limits, WindowInfo};

/// Sets its flag when dropped: shows that a call was let go of.
struct Dropped(Arc<AtomicBool>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A call that answers 7 after `ms`, flagging `dropped` when let go of.
fn call(ms: u64, dropped: &Arc<AtomicBool>) -> impl Future<Output = u32> {
    let guard = Dropped(dropped.clone());
    async move {
        let _guard = guard;
        sleep(Duration::from_millis(ms)).await;
        7
    }
}

#[test]
fn within_gives_the_output_in_time() {
    let dropped = Arc::default();
    let start = Instant::now();
    assert_eq!(
        block_on(within(Duration::from_secs(2), call(20, &dropped))),
        Some(7)
    );
    let took = start.elapsed();
    assert!(
        took >= Duration::from_millis(20) && took < Duration::from_secs(1),
        "{took:?}"
    );
}

#[test]
fn within_gives_up_at_the_limit_and_drops_the_call() {
    let dropped = Arc::default();
    let start = Instant::now();
    assert_eq!(
        block_on(within(Duration::from_millis(50), call(5_000, &dropped))),
        None
    );
    let took = start.elapsed();
    assert!(
        took >= Duration::from_millis(50) && took < Duration::from_secs(1),
        "{took:?}"
    );
    assert!(
        dropped.load(Ordering::SeqCst),
        "the call outlived its deadline"
    );
}

/// As with tokio's timeout: an output that is ready is taken even when
/// the limit has already passed, and a zero limit cuts a pending call at
/// once.
#[test]
fn a_ready_output_wins_over_a_spent_limit() {
    assert_eq!(block_on(within(Duration::ZERO, async { 7 })), Some(7));
    let start = Instant::now();
    assert_eq!(
        block_on(within(Duration::ZERO, future::pending::<u32>())),
        None
    );
    assert!(
        start.elapsed() < Duration::from_millis(100),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn sleep_waits_at_least_its_duration() {
    let start = Instant::now();
    block_on(sleep(Duration::from_millis(30)));
    let took = start.elapsed();
    assert!(
        took >= Duration::from_millis(30) && took < Duration::from_secs(1),
        "{took:?}"
    );
}

/// The client's per-call deadline outside any tokio runtime: the hung
/// app's read times out at 250 ms, as under `#[tokio::test]`.
#[test]
fn a_hung_app_times_out_with_no_tokio_runtime() {
    let t = FakeTree::new();
    let a = t.app(":1.1", 100, "slow");
    let frame = t.frame(&a, "/f", "Slow", &["a.x"]);
    let client = AtspiClient::with_tree(t, Limits::default());
    let win = WindowInfo {
        window_id: 1,
        pid: 100,
        app_id: String::new(),
        title: "Slow".into(),
    };
    block_on(async {
        assert!(client.actions(&win).await.unwrap().has("a.x"));
        client
            .tree_for_tests()
            .delay("actions", &frame, Duration::from_secs(30));
        let start = Instant::now();
        let slow = client.actions(&win).await;
        let took = start.elapsed();
        assert!(matches!(slow, Err(AtspiError::Timeout(_))), "{slow:?}");
        assert!(
            took >= Duration::from_millis(240) && took < Duration::from_secs(1),
            "{took:?}"
        );
    });
}

#[test]
fn a1_and_s1_share_one_within() {
    // Review FX-2: one implementation, so A1/G1 and S1 timing cannot drift.
    // An async fn's future is named after the function that made it.
    let a1 = within(Duration::ZERO, std::future::ready(1u8));
    let s1 = crate::app_call::within(Duration::ZERO, std::future::ready(1u8));
    let (a1, s1) = (std::any::type_name_of_val(&a1), std::any::type_name_of_val(&s1));
    assert_eq!(a1, s1);
    assert!(a1.contains("app_call"), "{a1}");
}
