//! The one deadline on calls into apps, used by S1 (`app_call`) and by
//! A1/G1 (`atspi::deadline` re-exports it). A file of its own, with no
//! other dependency on the crate, so the tests that build `src/atspi` on
//! its own can include it as their `app_call`.

use std::future::Future;
use std::time::Duration;

use futures_lite::future;

/// `fut`'s output, or None when it takes longer than `limit`. `fut` is
/// polled first, so an output ready at the limit is still taken; on a
/// timeout the call in flight is dropped and a late reply is discarded.
/// The one deadline for calls into apps: `atspi::deadline` re-exports it
/// for A1 and G1.
pub(crate) async fn within<T>(limit: Duration, fut: impl Future<Output = T>) -> Option<T> {
    future::or(async { Some(fut.await) }, async {
        async_io::Timer::after(limit).await;
        None
    })
    .await
}
