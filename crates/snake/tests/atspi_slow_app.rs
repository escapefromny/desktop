//! A1-5 over a real bus: an app that stops answering times out alone; and
//! A1-14 for both clients: connecting (a slow first GetAddress) is not
//! charged to the first call's read deadline (G1-10 for G1); and A1-19: a
//! GetAddress that does not answer is cut off by the connect bound. Two fake
//! AT-SPI apps (zbus objects in this process) on a private a11y bus (a
//! dbus-daemon), found through a fake org.a11y.Bus on a private session
//! bus. Only dbus-daemons are started (scrubbed, private, nothing
//! bus-activatable), so this runs in plain `cargo test`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

mod atspi_slow_rig;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use atspi::gtk3::Gtk3MenuClient;
use atspi::{AtspiClient, AtspiError, WindowInfo};
use atspi_slow_rig::{rig, rig_with, rt, win, HANG, SLOW_LAUNCH};

#[test]
fn a_hung_app_times_out_alone_without_a_reconnect() {
    let Some(r) = rig() else { return };
    let (fake, slow) = (r.fake.clone(), r.slow.clone());
    let rt = rt();
    rt.block_on(async {
        let c = AtspiClient::new(r.session().await);
        // A1-14: connecting is bounded by its own timeout, not charged to
        // the first call's 250 ms read deadline.
        let t0 = Instant::now();
        let first = c.actions(&win("Slow")).await;
        eprintln!(
            "first call (slow GetAddress): {first:?} after {:?}",
            t0.elapsed()
        );
        assert!(first.unwrap().has("a.x"));
        assert!(t0.elapsed() >= SLOW_LAUNCH);
        assert!(c.actions(&win("Fast")).await.unwrap().has("b.y"));

        slow.store(true, Ordering::SeqCst);
        let (sw, fw) = (win("Slow"), win("Fast"));
        let t0 = Instant::now();
        let (s, (f, fast_took)) = tokio::join!(c.actions(&sw), async {
            async_io::Timer::after(Duration::from_millis(20)).await;
            let t = Instant::now();
            (c.actions(&fw).await, t.elapsed())
        });
        let slow_took = t0.elapsed();
        eprintln!("slow: {s:?} after {slow_took:?}; fast after {fast_took:?}");
        assert!(matches!(s, Err(AtspiError::Timeout(_))), "{s:?}");
        assert!(
            slow_took >= Duration::from_millis(240) && slow_took < HANG,
            "{slow_took:?}"
        );
        let f = f.unwrap();
        assert!(f.has("b.y") && f.walk.is_none());
        assert!(fast_took < Duration::from_millis(150), "{fast_took:?}");

        // Not a bus failure: same connection, cache kept.
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1, "no reconnect");
        slow.store(false, Ordering::SeqCst);
        async_io::Timer::after(HANG).await;
        let again = c.actions(&win("Slow")).await.unwrap();
        assert!(again.has("a.x") && again.walk.is_none(), "{again:?}");
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    });
    drop(rt);
    r.shutdown();
}

/// G1-10: G1's first read connects before its deadlines start, as A1's
/// does (A1-14): a 400 ms GetAddress is not a 250 ms read timeout.
#[test]
fn g1s_first_read_is_not_charged_for_a_slow_connect() {
    let Some(r) = rig() else { return };
    let rt = rt();
    rt.block_on(async {
        let c = Gtk3MenuClient::new(r.session().await);
        let t0 = Instant::now();
        let first = c.menus(&win("Slow")).await;
        let took = t0.elapsed();
        eprintln!("first G1 read (slow GetAddress): {first:?} after {took:?}");
        let first = first.unwrap();
        assert!(first.read.is_some() && first.menus.is_empty(), "{first:?}");
        assert!(took >= SLOW_LAUNCH, "{took:?}");
        // Connected once; later calls reuse the connection.
        let again = c.menus(&win("Slow")).await.unwrap();
        assert!(again.read.is_none(), "cached: {again:?}");
        c.menus(&win("Fast")).await.unwrap();
        assert_eq!(r.fake.calls.load(Ordering::SeqCst), 1);
    });
    drop(rt);
    r.shutdown();
}

/// A GetAddress that does not answer in time: past the connect bound.
const NEVER: Duration = Duration::from_secs(3);

/// `call`, or None after 6 s (so a lost bound fails the test, not hangs it).
async fn bounded<T>(call: impl std::future::Future<Output = T>) -> Option<T> {
    futures_lite::future::or(async { Some(call.await) }, async {
        async_io::Timer::after(Duration::from_secs(6)).await;
        None
    })
    .await
}

/// A1-19: the connect bound (1 s, held under the connection lock) holds.
/// GetAddress takes 3 s: the first call fails with the connect error after
/// the bound, not when GetAddress answers. A second window's call waits
/// behind it no longer than that, then its own try is bounded the same way.
/// Nothing is cached: once GetAddress answers, the next call connects.
#[test]
fn a_get_address_that_does_not_answer_is_cut_off_by_the_connect_bound() {
    let Some(r) = rig_with(NEVER) else { return };
    let rt = rt();
    rt.block_on(async {
        let c = AtspiClient::new(r.session().await);
        let t0 = Instant::now();
        let call = |w: WindowInfo, after: Duration| {
            let c = &c;
            async move {
                async_io::Timer::after(after).await;
                // Boxed: two clients' futures side by side overflow the
                // test thread's stack in a debug build.
                let got = bounded(Box::pin(c.actions(&w))).await;
                (got, t0.elapsed())
            }
        };
        let ((first, first_at), (second, second_at)) = tokio::join!(
            call(win("Slow"), Duration::ZERO),
            call(win("Fast"), Duration::from_millis(20))
        );
        eprintln!("first: {first:?} at {first_at:?}; second: {second:?} at {second_at:?}");
        let want = "no a11y bus connection within 1000 ms";
        for (n, got) in [("first", &first), ("second", &second)] {
            match got {
                Some(Err(AtspiError::Bus(m))) if m.contains(want) => {}
                other => panic!("{n}: {other:?}"),
            }
        }
        let bound = Duration::from_millis(1000)..Duration::from_millis(1500);
        assert!(bound.contains(&first_at), "first after {first_at:?}");
        // Held behind the first's connect (at most its bound), then its own.
        assert!(
            bound.contains(&(second_at - first_at)),
            "second {second_at:?}, first {first_at:?}"
        );
        assert_eq!(r.fake.calls.load(Ordering::SeqCst), 2, "one try each");

        *r.fake.delay.lock().unwrap() = Duration::ZERO;
        let again = bounded(Box::pin(c.actions(&win("Slow")))).await;
        assert!(again.unwrap().unwrap().has("a.x"));
        assert_eq!(r.fake.calls.load(Ordering::SeqCst), 3);
    });
    drop(rt);
    r.shutdown();
}
