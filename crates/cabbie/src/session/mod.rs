//! Everything `cabbie serve` runs beside the daemon loop: the
//! `com.escapefromny.cabbie1` service, runtime toggles in `runtime.toml`,
//! config hot reload, desktop notifications and the KVM watcher.
//!
//! Threads (std::thread and channels only):
//!
//! - zbus's executor runs the D-Bus methods, through [`DaemonControl`],
//!   which hands each change to the daemon's main thread and waits for it
//!   to apply, so `Status()` right after a call sees it;
//! - `cabbie-status` sends `StatusChanged` after a change that started in
//!   the daemon (hotplug, a reload, the KVM watcher, a builtin), told by
//!   the daemon's [`observer::StatusObserver`];
//! - `cabbie-notify`, `cabbie-config-watch` and `cabbie-kvm` come from the
//!   library crates; `cabbie-screen` carries screen-focus changes to the
//!   engine, `cabbie-ibus` tells it whether IBus runs, and
//!   `cabbie-runtime` saves toggles a builtin made.
//!
//! The daemon's main thread never waits on any of them, and none of them
//! holds the service's lock while waiting on the main thread, so nothing
//! can deadlock.

mod control;
mod effects;
mod ibus;
mod kvm;
mod observer;
mod reload;
mod snapshot;
mod start;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cabbie_core::env::Environment;
use cabbie_dbus::Log;
use cabbie_kvm::WatcherConfig;
#[cfg(test)]
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

pub use control::DaemonControl;
pub use start::Session;

/// Which bus to serve on and send notifications through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bus {
    /// The user's session bus (`DBUS_SESSION_BUS_ADDRESS`).
    Session,
    /// A private bus at this address, in tests.
    #[cfg(test)]
    Address(String),
}

impl Bus {
    pub fn builder(&self) -> zbus::Result<Builder<'static>> {
        match self {
            Bus::Session => Builder::session(),
            #[cfg(test)]
            Bus::Address(a) => Builder::address(a.as_str()),
        }
    }

    #[cfg(test)]
    pub fn connect(&self) -> zbus::Result<Connection> {
        self.builder()?.build()
    }
}

/// Where the session finds what it needs.
pub struct Env {
    /// The config trees, lowest priority first.
    pub roots: Vec<PathBuf>,
    pub bus: Bus,
    /// `runtime.toml`.
    pub runtime: PathBuf,
    /// How the KVM watcher looks, when `screen_focus.watch` is on.
    pub kvm: WatcherConfig,
    /// How long the config trees must be quiet before a reload.
    pub debounce: Duration,
    /// Where warnings go (the log, or a test's list).
    pub log: Log,
    /// The desktop, distro and desktop version the engine is given, as
    /// `cabbie serve` detected them at startup.
    pub environment: Environment,
}

impl std::fmt::Debug for Env {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Env")
            .field("roots", &self.roots)
            .field("bus", &self.bus)
            .field("runtime", &self.runtime)
            .field("environment", &self.environment)
            .finish_non_exhaustive()
    }
}

/// A lock that a panicking holder did not leave unusable: every value
/// behind these locks is replaced whole, so it is never half-written.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The production [`Log`]: a warning in the journal.
pub fn warn_log() -> Log {
    std::sync::Arc::new(|line: &str| log::warn!("{line}"))
}
