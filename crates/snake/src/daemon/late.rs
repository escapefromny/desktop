//! S1-10: a bar read that timed out (S1-9) gives the baseline frame, but
//! snake keeps waiting, up to `LATE_REPLY_CAP`, for the app's late reply.
//! When it comes while the same focus is current, snake emits MenusChanged
//! and the extension asks again (FocusChanged), now of an app that
//! answers. When focus has moved on, or the cap passes, nothing is emitted.
//!
//! One wait at most: a new one, or any later focus, ends the one before.
//! The refetch a late reply caused does not wait again if it times out
//! too, so an app that is always slow cannot keep the bar refetching.

use std::sync::atomic::Ordering;

use tokio::task::JoinHandle;
use zbus::object_server::SignalEmitter;

use crate::app_call::{Late, LATE_REPLY_CAP};
use crate::state::{FrameContext, MenuSource, State};

use super::Daemon;

/// The pending wait, and the focus whose late reply raised MenusChanged.
#[derive(Debug, Default)]
pub(crate) struct LateWaits {
    /// The focus generation whose bar read waits for its late reply.
    waiting: Option<(u64, JoinHandle<()>)>,
    /// The focus generation, and its source, whose late reply raised
    /// MenusChanged: the next generation is the extension's refetch.
    answered: Option<(u64, MenuSource)>,
}

/// What `LateWaits::arm` did.
#[derive(Debug, PartialEq)]
enum Armed {
    Started,
    /// This focus, or a later one, already waits.
    AlreadyWaiting,
    /// The read was the refetch for a late reply: no second wait.
    Refetch,
}

impl LateWaits {
    /// Starts the wait (`spawn`) for the bar read of `generation`, which
    /// timed out, ending any wait of an earlier focus.
    fn arm(&mut self, generation: u64, source: &MenuSource, spawn: impl FnOnce() -> JoinHandle<()>) -> Armed {
        if let Some((answered, from)) = self.answered.take() {
            if answered + 1 == generation && from == *source {
                return Armed::Refetch;
            }
        }
        if self.waiting.as_ref().is_some_and(|(g, _)| *g >= generation) {
            return Armed::AlreadyWaiting;
        }
        self.supersede(generation);
        self.waiting = Some((generation, spawn()));
        Armed::Started
    }

    /// The late reply for `generation` came while `current` is the focus:
    /// whether to emit MenusChanged, which is so only for the same focus.
    /// Then the next focus, the extension's refetch, does not wait again.
    fn answered(&mut self, generation: u64, source: MenuSource, current: u64) -> bool {
        if current != generation {
            return false;
        }
        self.answered = Some((generation, source));
        true
    }

    /// Ends the wait of any focus before `generation`: its reply, late or
    /// not, can no longer change the bar.
    pub(crate) fn supersede(&mut self, generation: u64) {
        if self.waiting.as_ref().is_some_and(|(g, _)| *g < generation) {
            if let Some((_, task)) = self.waiting.take() {
                task.abort();
            }
        }
    }
}

impl Daemon {
    /// The bar read for `ctx` timed out with `late` in flight: wait for its
    /// reply without holding any lock (S1-10).
    pub(super) fn wait_late(&self, ctx: &FrameContext, late: Late) {
        let generation = ctx.generation;
        if self.state.focus_seq.load(Ordering::SeqCst) != generation {
            return;
        }
        let state = self.state.clone();
        let source = ctx.source.clone();
        let spawn = || self.state.tokio_handle.spawn(wait(state, generation, source, late));
        let armed = self.state.late.lock().unwrap().arm(generation, &ctx.source, spawn);
        match armed {
            Armed::Started => println!("  [late] waiting up to {:?} for the app's late reply", LATE_REPLY_CAP),
            Armed::AlreadyWaiting => println!("  [late] a wait for this focus is already pending"),
            Armed::Refetch => println!("  [late] the refetch timed out too: not waiting again"),
        }
    }
}

/// Waits for `late`; if the app replies within the cap while `generation`
/// is still the focus, records that and emits MenusChanged.
async fn wait(state: State, generation: u64, source: MenuSource, late: Late) {
    if !late.answered_within(LATE_REPLY_CAP).await {
        println!("  [late] no reply within {:?}: the bar keeps its baselines", LATE_REPLY_CAP);
        return;
    }
    let current = state.focus_seq.load(Ordering::SeqCst);
    if !state.late.lock().unwrap().answered(generation, source, current) {
        println!("  [late] the app answered after focus moved on");
        return;
    }
    println!("  [late] the app answered: emitting MenusChanged");
    let conn = state.daemon_conn.lock().await.clone().unwrap_or(state.conn.clone());
    match SignalEmitter::new(&conn, "/com/escapefromny/snake") {
        Ok(ctxt) => {
            let _ = Daemon::menus_changed(&ctxt).await;
        }
        Err(e) => eprintln!("  [late] SignalEmitter failed: {}", e),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    use tokio::runtime::{Builder, Runtime};

    use super::*;

    fn rt() -> Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    struct Dropped(Arc<AtomicBool>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// A wait that never ends by itself; `dropped` is set once it is ended.
    fn pending(rt: &Runtime, dropped: &Arc<AtomicBool>) -> JoinHandle<()> {
        let guard = Dropped(dropped.clone());
        rt.spawn(async move {
            let _guard = guard;
            futures_lite::future::pending::<()>().await;
        })
    }

    /// Runs `rt` until `flag` is set, so an aborted task is dropped.
    fn ended(rt: &Runtime, flag: &AtomicBool) -> bool {
        for _ in 0..100 {
            if flag.load(Ordering::SeqCst) {
                return true;
            }
            rt.block_on(futures_lite::future::yield_now());
        }
        false
    }

    fn gmenu(bus: &str) -> MenuSource {
        MenuSource::GMenuModel {
            bus_name: bus.into(),
            menubar_path: "/m".into(),
            app_actions_path: String::new(),
            win_actions_path: String::new(),
        }
    }

    #[test]
    fn one_wait_per_focus_and_a_later_focus_ends_the_earlier_wait() {
        let rt = rt();
        let mut w = LateWaits::default();
        let (first, second, extra) = (Arc::default(), Arc::default(), Arc::default());
        assert_eq!(w.arm(3, &gmenu(":1.5"), || pending(&rt, &first)), Armed::Started);
        assert_eq!(w.arm(3, &gmenu(":1.5"), || pending(&rt, &extra)), Armed::AlreadyWaiting);
        assert_eq!(w.arm(2, &gmenu(":1.5"), || pending(&rt, &extra)), Armed::AlreadyWaiting);
        assert!(!ended(&rt, &first), "the first wait ended early");
        assert_eq!(w.arm(4, &gmenu(":1.5"), || pending(&rt, &second)), Armed::Started);
        assert!(ended(&rt, &first), "the earlier focus's wait was left running");
        assert!(!ended(&rt, &second));
        w.supersede(4);
        assert!(!ended(&rt, &second), "a focus's own install ended its wait");
        w.supersede(5);
        assert!(ended(&rt, &second), "a later focus left the wait running");
        assert!(!extra.load(Ordering::SeqCst) && w.waiting.is_none());
    }

    #[test]
    fn a_late_reply_counts_only_while_its_focus_is_current() {
        let mut w = LateWaits::default();
        assert!(!w.answered(4, gmenu(":1.5"), 5));
        assert!(w.answered.is_none());
        assert!(w.answered(5, gmenu(":1.5"), 5));
        assert_eq!(w.answered, Some((5, gmenu(":1.5"))));
    }

    #[test]
    fn the_refetch_after_a_late_reply_does_not_wait_again() {
        let rt = rt();
        let mut w = LateWaits { answered: Some((6, gmenu(":1.5"))), ..LateWaits::default() };
        let flag = Arc::default();
        assert_eq!(w.arm(7, &gmenu(":1.5"), || pending(&rt, &flag)), Armed::Refetch);
        assert!(w.waiting.is_none() && w.answered.is_none());
        // Only that once: the next focus of the same app waits again.
        assert_eq!(w.arm(8, &gmenu(":1.5"), || pending(&rt, &flag)), Armed::Started);
    }

    #[test]
    fn another_focus_after_a_late_reply_still_waits() {
        let rt = rt();
        for (answered, generation, source) in [(6, 7, gmenu(":1.9")), (6, 8, gmenu(":1.5")), (6, 6, gmenu(":1.5"))] {
            let mut w = LateWaits { answered: Some((answered, gmenu(":1.5"))), ..LateWaits::default() };
            let flag = Arc::default();
            assert_eq!(w.arm(generation, &source, || pending(&rt, &flag)), Armed::Started, "{generation} {source:?}");
            w.supersede(u64::MAX);
            assert!(ended(&rt, &flag));
        }
    }
}
