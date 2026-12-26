//! What the AT-SPI reads of a focus gave, kept for the extension's refetch
//! (R4-1, B1-12; first M1b-3).
//!
//! FocusChanged never waits for an AT-SPI read: the frame is built from
//! what needs no AT-SPI answer, and the reads go on as tasks (`updates`).
//! When they land while their focus is current, snake keeps what they
//! gave here, and emits MenusChanged when that changes what FocusChanged
//! returns. The extension's refetch after any MenusChanged snake emits
//! for the focus (an update, or a late harvest) is served from what is
//! kept (FocusChanged for the same window, with no other focus installed
//! in between) instead of reading again, so it starts no second round of
//! reads and no second update loop. Reads still running then give their
//! update to the refetch.
//!
//! A focus and the refetches served from its kept results are one focus
//! (`FrameContext::origin`, the generation of the FocusChanged that started
//! the reads): an update for it is still current while the installed
//! context has that origin and window and no later focus is in flight.

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use zbus::object_server::SignalEmitter;

use crate::atspi::gtk3::Gtk3Menu;
use crate::atspi::WindowInfo;
use crate::resolve::Step;
use crate::state::{FrameContext, State};

use super::Daemon;

#[cfg(test)]
#[path = "late_reads_tests.rs"]
mod tests;

/// How long a late result waits for its own focus to be installed (the
/// FocusChanged that started it, or its refetch, may still be building
/// its reply).
const INSTALL_WAIT: Duration = Duration::from_secs(1);

/// What a focus's AT-SPI reads gave, for the refetch.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    pub(crate) menus: Option<Vec<Gtk3Menu>>,
    pub(crate) actions: Option<BTreeSet<String>>,
}

/// The focus whose reads are kept: its origin, its window, what its reads
/// gave once they landed, and whether snake asked the extension for a
/// refetch (MenusChanged) that has not come yet.
#[derive(Debug)]
struct KeptFor {
    origin: u64,
    window: WindowInfo,
    reads: Option<Kept>,
    due: bool,
}

/// The reads kept for the extension's refetch, of one focus at most.
#[derive(Debug, Default)]
pub(crate) struct LateReads {
    kept: Option<KeptFor>,
}

impl LateReads {
    /// The entry of focus `origin` of `window`, made if another focus's
    /// is kept (which is dropped).
    fn entry(&mut self, origin: u64, window: &WindowInfo) -> &mut KeptFor {
        if !self
            .kept
            .as_ref()
            .is_some_and(|k| k.origin == origin && k.window == *window)
        {
            self.kept = Some(KeptFor {
                origin,
                window: window.clone(),
                reads: None,
                due: false,
            });
        }
        self.kept.as_mut().expect("just set")
    }

    /// The reads of focus `origin` of `window` landed (while it is
    /// current): what its refetch uses from now on. Replaces what an
    /// earlier read of the same focus gave.
    pub(crate) fn landed(&mut self, origin: u64, window: &WindowInfo, kept: Kept) {
        self.entry(origin, window).reads = Some(kept);
    }

    /// Snake emits MenusChanged for focus `origin` of `window`: its next
    /// FocusChanged is the refetch. False when one was already due (the
    /// extension will read the bar once, with what is kept then).
    pub(crate) fn arm(&mut self, origin: u64, window: &WindowInfo) -> bool {
        !std::mem::replace(&mut self.entry(origin, window).due, true)
    }

    /// Whether a refetch of focus `origin` of `window` is due.
    pub(crate) fn is_due(&self, origin: u64, window: &WindowInfo) -> bool {
        self.kept
            .as_ref()
            .is_some_and(|k| k.origin == origin && k.window == *window && k.due)
    }

    /// For the FocusChanged `generation` of `window`, while `current` is
    /// installed: when it is the refetch due for the focus installed
    /// (that focus, or a refetch of it, for the same window), that focus's
    /// origin and what its reads gave (None while they still run). Any
    /// other FocusChanged drops what is kept. Either way the refetch is
    /// served once: the next FocusChanged reads again unless snake asks
    /// for another refetch.
    pub(crate) fn take_for(
        &mut self,
        generation: u64,
        window: &WindowInfo,
        current: &FrameContext,
    ) -> Option<(u64, Option<Kept>)> {
        let k = self.kept.as_mut()?;
        let refetch = k.due
            && k.window == *window
            && current.window == *window
            && current.origin == k.origin
            && current.generation < generation;
        if !refetch {
            self.kept = None;
            return None;
        }
        k.due = false;
        Some((k.origin, k.reads.clone()))
    }
}

/// Whether the installed `current` is focus `origin` of `window` (or a
/// refetch of it) and the latest focus (`seq`): an update for it is not
/// stale.
pub(super) fn same_focus(
    seq: u64,
    current: &FrameContext,
    origin: u64,
    window: &WindowInfo,
) -> bool {
    seq == current.generation && current.origin == origin && current.window == *window
}

/// The installed context once no FocusChanged is in flight (the latest
/// started is installed), or after `INSTALL_WAIT`, with the latest
/// generation started. No lock is held while waiting.
pub(super) async fn settled(state: &State) -> (u64, FrameContext) {
    let started = Instant::now();
    loop {
        let current = state.frame.lock().await.clone();
        let seq = state.focus_seq.load(Ordering::SeqCst);
        if current.generation >= seq || started.elapsed() >= INSTALL_WAIT {
            return (seq, current);
        }
        async_io::Timer::after(Duration::from_millis(20)).await;
    }
}

/// The installed context, when `applies(seq, current)` once focus
/// `generation` is installed, a later one started or is installed, or
/// `INSTALL_WAIT` has passed. No lock is held while waiting.
pub(super) async fn installed_where(
    state: &State,
    generation: u64,
    applies: impl Fn(u64, &FrameContext) -> bool,
) -> Option<FrameContext> {
    let started = Instant::now();
    loop {
        let current = state.frame.lock().await.clone();
        let seq = state.focus_seq.load(Ordering::SeqCst);
        if current.generation >= generation
            || seq != generation
            || started.elapsed() >= INSTALL_WAIT
        {
            return applies(seq, &current).then_some(current);
        }
        async_io::Timer::after(Duration::from_millis(20)).await;
    }
}

/// Whether focus `generation` is the latest one (`seq`), installed
/// (`current`) with `step`.
pub(super) fn current_on(seq: u64, current: &FrameContext, generation: u64, step: Step) -> bool {
    seq == generation && current.generation == generation && current.step == step
}

/// Asks the extension to read the bar again.
pub(super) async fn emit_menus_changed(state: &State) {
    let conn = state
        .daemon_conn
        .lock()
        .await
        .clone()
        .unwrap_or(state.conn.clone());
    match SignalEmitter::new(&conn, "/com/escapefromny/snake") {
        Ok(ctxt) => {
            let _ = Daemon::menus_changed(&ctxt).await;
        }
        Err(e) => eprintln!("  [late] SignalEmitter failed: {e}"),
    }
}
