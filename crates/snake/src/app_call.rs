//! Calls into an app while a menu is built carry a short bound (S1-2,
//! S1-9): a busy or hung app cannot hold up its own bar. A call that does
//! not answer in time counts as a missing source, and the menu is built
//! from what is left (normally the keystrokes and the frame's baselines).
//!
//! A bar read that timed out may keep its call (S1-10): `bounded_or_late`
//! hands back the call still in flight, so snake can learn, within
//! `LATE_REPLY_CAP`, that the app answered after all.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

mod within;

pub(crate) use within::within;

/// How long snake waits for any one call into an app while building a
/// menu.
pub(crate) const APP_CALL_TIMEOUT: Duration = Duration::from_millis(250);

/// An app did not answer a call within `APP_CALL_TIMEOUT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TimedOut;

/// How long snake keeps waiting for the late reply of a bar read that
/// timed out (S1-10), counted from the timeout. A busy period long enough
/// to miss the 250 ms bound is typically an app starting or loading a
/// document, which mostly ends within a second or two; 5 s covers that
/// with room. Past it the user has most likely moved on or refocused
/// (which reads the app again anyway), and a bar redrawn that late would
/// change under someone already using the baseline menus.
pub(crate) const LATE_REPLY_CAP: Duration = Duration::from_secs(5);

/// A call into the app that missed `APP_CALL_TIMEOUT`, still in flight:
/// it completes when the app replies (or the call fails).
pub(crate) struct Late(Pin<Box<dyn Future<Output = ()> + Send>>);

impl Late {
    /// Whether the app replied within `cap`. Either way the call is
    /// dropped when this returns, so nothing is left waiting on it.
    pub(crate) async fn answered_within(self, cap: Duration) -> bool {
        within(cap, self.0).await.is_some()
    }
}

/// `fut`'s output, or TimedOut after `APP_CALL_TIMEOUT`.
pub(crate) async fn bounded<T>(fut: impl Future<Output = T>) -> Result<T, TimedOut> {
    within(APP_CALL_TIMEOUT, fut).await.ok_or(TimedOut)
}

/// `fut`'s output, or after `APP_CALL_TIMEOUT` the call itself, still in
/// flight, as `Late`. `fut` must own what it uses, since it may outlive
/// the read that started it.
pub(crate) async fn bounded_or_late<T>(fut: impl Future<Output = T> + Send + 'static) -> Result<T, Late> {
    let mut fut = Box::pin(fut);
    match within(APP_CALL_TIMEOUT, &mut fut).await {
        Some(out) => Ok(out),
        None => Err(Late(Box::pin(async move {
            fut.await;
        }))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use futures_lite::future::block_on;

    use super::*;

    #[test]
    fn within_gives_the_output_in_time_and_none_after_the_limit() {
        assert_eq!(block_on(within(Duration::from_millis(200), async { 7 })), Some(7));
        let start = Instant::now();
        let late = block_on(within(Duration::from_millis(50), async {
            async_io::Timer::after(Duration::from_secs(5)).await;
            7
        }));
        assert_eq!(late, None);
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    }

    #[test]
    fn bounded_gives_up_after_the_app_call_timeout() {
        assert_eq!(block_on(bounded(async { 7 })), Ok(7));
        let start = Instant::now();
        let late = block_on(bounded(async {
            async_io::Timer::after(Duration::from_secs(5)).await;
            7
        }));
        assert_eq!(late, Err(TimedOut));
        let took = start.elapsed();
        assert!(took >= APP_CALL_TIMEOUT && took < Duration::from_secs(2), "{took:?}");
    }

    /// Sets its flag when dropped: shows that a call was let go of.
    struct Dropped(Arc<AtomicBool>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// A call that replies after `ms`, flagging `dropped` when let go of.
    fn call(ms: u64, dropped: &Arc<AtomicBool>) -> impl Future<Output = u32> + Send + 'static {
        let guard = Dropped(dropped.clone());
        async move {
            let _guard = guard;
            async_io::Timer::after(Duration::from_millis(ms)).await;
            7
        }
    }

    #[test]
    fn bounded_or_late_gives_the_output_in_time() {
        let dropped = Arc::default();
        assert!(matches!(block_on(bounded_or_late(call(0, &dropped))), Ok(7)));
    }

    #[test]
    fn a_late_call_is_kept_and_its_reply_is_seen_within_the_cap() {
        let dropped = Arc::default();
        let start = Instant::now();
        let Err(late) = block_on(bounded_or_late(call(600, &dropped))) else { panic!("answered in time") };
        assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
        assert!(!dropped.load(Ordering::SeqCst), "the late call was dropped at the timeout");
        assert!(block_on(late.answered_within(Duration::from_secs(2))));
        assert!(start.elapsed() >= Duration::from_millis(600), "{:?}", start.elapsed());
    }

    #[test]
    fn a_call_not_answered_within_the_cap_is_dropped_at_the_cap() {
        let dropped = Arc::default();
        let Err(late) = block_on(bounded_or_late(call(10_000, &dropped))) else { panic!("answered in time") };
        let start = Instant::now();
        assert!(!block_on(late.answered_within(Duration::from_millis(300))));
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(300) && took < Duration::from_secs(2), "{took:?}");
        assert!(dropped.load(Ordering::SeqCst), "the call outlived the cap");
    }
}
