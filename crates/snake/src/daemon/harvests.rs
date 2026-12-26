//! Harvesting an app (H1) for resolution step 4, off the async executor.
//!
//! A harvest reads files only, but a first harvest of a large binary takes
//! tens of milliseconds to about a second (H1's budgets bound it), so it
//! runs on a thread of its own (std::thread: one short-lived thread per
//! app, capped below, needs no pool), never on the executor, and no lock
//! is held while it runs. FocusChanged waits for it at most `FOCUS_WAIT`;
//! a harvest that ends after its callers stopped waiting is kept, and the
//! `on_late` of the last caller that gave up runs (M1b-6: a FocusChanged
//! that joined a running harvest is the current focus, not the one that
//! started it), so the daemon can ask the extension to read the bar again
//! while that focus is current.
//!
//! Bounded: at most `MAX_RUNNING` harvests at once (more are not started:
//! the app gets step 5 for this focus and is tried again on its next), one
//! per app, results kept for `KEEP` (a focus within it reads no file;
//! after it the harvest goes through H1's on-disk cache again, which
//! notices an updated binary) and for at most `MAX_KEPT` apps.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app_call::within;
use crate::harvest::{self, AppDraft, HarvestEnv};

#[cfg(test)]
#[path = "harvests_tests.rs"]
mod tests;

pub(crate) const FOCUS_WAIT: Duration = Duration::from_millis(500);
pub(crate) const MAX_RUNNING: usize = 2;
pub(crate) const KEEP: Duration = Duration::from_secs(60);
pub(crate) const MAX_KEPT: usize = 64;

type Draft = Option<Arc<AppDraft>>;

/// What runs when a harvest ends after its callers stopped waiting.
type OnLate = Box<dyn FnOnce() + Send>;

/// The `on_late` of the last caller that stopped waiting, if any.
type LateCall = Arc<Mutex<Option<OnLate>>>;

/// Harvests one app (H1, or a fake in the tests).
type Runner = Arc<dyn Fn(&str) -> Draft + Send + Sync>;

/// One app's harvest: running (the receiver closes when it ends) or done.
enum Slot {
    Running(async_channel::Receiver<()>, LateCall),
    Done(Instant, Draft),
}

type Slots = Arc<Mutex<HashMap<String, Slot>>>;

pub(crate) struct Harvests {
    run: Runner,
    slots: Slots,
}

impl std::fmt::Debug for Harvests {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Harvests")
    }
}

/// What `get` found.
#[derive(Debug)]
pub(crate) enum Got {
    /// The harvest, or None when the app has none (no desktop file, no
    /// usable binary).
    Ready(Draft),
    /// Still running after the wait, or not started (too many running).
    Pending,
}

impl Harvests {
    pub(crate) fn new(env: HarvestEnv) -> Self {
        Harvests { run: Arc::new(move |id: &str| run(id, &env)), slots: Arc::default() }
    }

    /// Harvests run by `run` instead of H1.
    #[cfg(test)]
    fn with_runner(run: Runner) -> Self {
        Harvests { run, slots: Arc::default() }
    }

    /// The harvest for `app_id`, waiting up to `wait` for one that runs.
    /// When the wait gives up, `on_late` replaces the `on_late` of any
    /// earlier caller that gave up on the same harvest, and runs, on the
    /// harvest's thread, when the harvest ends.
    pub(crate) async fn get(&self, app_id: &str, wait: Duration, on_late: impl FnOnce() + Send + 'static) -> Got {
        if app_id.is_empty() || app_id == "?" {
            return Got::Ready(None);
        }
        let (running, late) = {
            let mut slots = self.slots.lock().unwrap();
            match slots.get(app_id) {
                Some(Slot::Done(at, draft)) if at.elapsed() < KEEP => return Got::Ready(draft.clone()),
                Some(Slot::Running(rx, late)) => (rx.clone(), late.clone()),
                _ => match self.start(&mut slots, app_id) {
                    Some(running) => running,
                    None => return Got::Pending,
                },
            }
        };
        // The thread drops its sender once the result is stored. recv()
        // gives Err then (closed), which ends the wait as well.
        let ended = within(wait, running.recv()).await.is_some();
        if !ended {
            *late.lock().unwrap() = Some(Box::new(on_late));
        }
        // Read after leaving `on_late`: either this sees the result, or the
        // thread, which takes it after storing the result, runs it (or
        // both).
        match self.slots.lock().unwrap().get(app_id) {
            Some(Slot::Done(_, draft)) => Got::Ready(draft.clone()),
            _ => Got::Pending,
        }
    }

    /// Starts the harvest thread for `app_id`, unless `MAX_RUNNING` run.
    fn start(&self, slots: &mut HashMap<String, Slot>, app_id: &str) -> Option<(async_channel::Receiver<()>, LateCall)> {
        let running = slots.values().filter(|s| matches!(s, Slot::Running(..))).count();
        if running >= MAX_RUNNING {
            println!("  [harvest] {MAX_RUNNING} harvests running: {app_id} not started");
            return None;
        }
        if slots.len() >= MAX_KEPT {
            slots.retain(|_, s| matches!(s, Slot::Running(..)));
        }
        let (tx, rx) = async_channel::bounded::<()>(1);
        let late = LateCall::default();
        slots.insert(app_id.to_string(), Slot::Running(rx.clone(), late.clone()));
        let (runner, id, shared, waiter) = (self.run.clone(), app_id.to_string(), self.slots.clone(), late.clone());
        let spawned = std::thread::Builder::new().name("snake-harvest".into()).spawn(move || {
            let draft = runner(&id);
            shared.lock().unwrap().insert(id, Slot::Done(Instant::now(), draft));
            drop(tx);
            let on_late = waiter.lock().unwrap().take();
            if let Some(on_late) = on_late {
                on_late();
            }
        });
        if let Err(e) = spawned {
            eprintln!("  [harvest] cannot start a thread: {e}");
            slots.remove(app_id);
            return None;
        }
        Some((rx, late))
    }
}

fn run(id: &str, env: &HarvestEnv) -> Draft {
    let started = Instant::now();
    match harvest::harvest_app(id, env) {
        Ok(h) => {
            let from = if h.cached { " (from the cache)" } else { "" };
            println!("  [harvest] {id}: {} menus in {:?}{from}", h.draft.menus.len(), started.elapsed());
            Some(Arc::new(h.draft))
        }
        Err(e) => {
            println!("  [harvest] {id}: {e}");
            None
        }
    }
}
