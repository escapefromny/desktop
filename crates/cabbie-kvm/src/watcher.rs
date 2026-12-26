//! The watcher thread and its handle.
//!
//! ```no_run
//! use std::path::PathBuf;
//! use cabbie_kvm::{FocusSource, KvmWatcher, ScreenFocus, WatchEvent, WatcherConfig};
//!
//! let (focus, changes) = ScreenFocus::new();
//! let config = WatcherConfig::new(PathBuf::from("/home/me"));
//! let (watcher, events) = KvmWatcher::spawn(config, focus.clone())?;
//!
//! // D-Bus `SetScreenFocus(false)` writes the same state; latest write wins.
//! focus.set(false, FocusSource::External);
//!
//! // The binary logs each failure (exactly one line each) ...
//! for event in events.try_iter() {
//!     if let WatchEvent::Failed(error) = event {
//!         eprintln!("{error}");
//!     }
//! }
//! // ... and the engine follows `changes`.
//! for change in changes.try_iter() {
//!     let _remap = change.has_focus;
//! }
//! watcher.stop();
//! # Ok::<(), std::io::Error>(())
//! ```

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use jiff::tz::TimeZone;

use crate::clock::{Clock, SystemClock};
use crate::error::WatchError;
use crate::focus::{FocusSource, ScreenFocus};
use crate::product::Product;
use crate::runner::Runner;

/// What the watcher is doing. Each is sent when the watcher's situation
/// changes, never repeated while it stays the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchEvent {
    /// This machine is a server and `log` is followed.
    Following {
        product: Product,
        pid: u32,
        log: PathBuf,
    },
    /// Only client-role processes run; screen focus stays on.
    Client { product: Product },
    /// No supported server or client process runs.
    Idle,
    /// The watcher cannot follow a log; screen focus is on. Log it once.
    Failed(WatchError),
}

/// Where and how the watcher looks.
#[derive(Clone, Debug)]
pub struct WatcherConfig {
    /// The proc filesystem to scan.
    pub proc_root: PathBuf,
    /// The user's home, for home-relative log paths.
    pub home: PathBuf,
    /// Prefix for the absolute default log paths (`/var/log/...`): `/`
    /// outside tests.
    pub root: PathBuf,
    /// The clock behind the 8-hour staleness rule.
    pub clock: Arc<dyn Clock>,
    /// The zone the products' local-time stamps are read in.
    pub time_zone: TimeZone,
    /// How often processes are rescanned and the log is polled even without
    /// inotify activity.
    pub rescan_interval: Duration,
}

impl WatcherConfig {
    /// `/proc`, `/`, the system clock and zone, rescanning every two
    /// seconds.
    pub fn new(home: PathBuf) -> Self {
        WatcherConfig {
            proc_root: PathBuf::from("/proc"),
            home,
            root: PathBuf::from("/"),
            clock: Arc::new(SystemClock),
            time_zone: TimeZone::system(),
            rescan_interval: Duration::from_secs(2),
        }
    }
}

#[derive(Debug)]
pub(crate) enum Msg {
    Fs(notify::Result<notify::Event>),
    Stop,
}

/// A running watcher thread. Dropping it stops the thread too.
#[derive(Debug)]
pub struct KvmWatcher {
    wake: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
}

impl KvmWatcher {
    /// Starts the watcher thread. It writes screen focus to `focus` as
    /// [`FocusSource::Watcher`] and reports what it is doing on the returned
    /// receiver. Fails only if the thread cannot be spawned.
    pub fn spawn(
        config: WatcherConfig,
        focus: ScreenFocus,
    ) -> io::Result<(KvmWatcher, Receiver<WatchEvent>)> {
        let (wake, rx) = mpsc::channel();
        let (events_tx, events) = mpsc::channel();
        let interval = config.rescan_interval;
        let guard = Guard {
            focus: focus.clone(),
            events: events_tx.clone(),
        };
        let runner = Runner::new(config, focus, events_tx, wake.clone());
        let thread = thread::Builder::new()
            .name("cabbie-kvm".into())
            .spawn(move || run(runner, rx, interval, guard))?;
        Ok((
            KvmWatcher {
                wake,
                thread: Some(thread),
            },
            events,
        ))
    }

    /// Stops the thread and waits for it. Screen focus is restored if the
    /// watcher had turned it off.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let _ = self.wake.send(Msg::Stop);
        if let Some(thread) = self.thread.take() {
            // A panic was already reported by the guard.
            let _ = thread.join();
        }
    }
}

impl Drop for KvmWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Restores focus however the thread ends, and reports a panic.
struct Guard {
    focus: ScreenFocus,
    events: Sender<WatchEvent>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.focus.restore(FocusSource::Watcher);
        if thread::panicking() {
            let _ = self.events.send(WatchEvent::Failed(WatchError::Panicked));
        }
    }
}

fn run(mut runner: Runner, rx: Receiver<Msg>, interval: Duration, _guard: Guard) {
    runner.tick();
    loop {
        match rx.recv_timeout(interval) {
            Ok(Msg::Fs(event)) => runner.activity(event),
            Err(RecvTimeoutError::Timeout) => runner.tick(),
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    runner.shutdown();
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;
