//! Screen-focus tracking for keyboard-sharing (KVM) software.
//!
//! This crate owns the watcher thread for Deskflow, Synergy, Input Leap and
//! Barrier: finding the running server process via `/proc`, choosing and
//! following its log with inotify across rotation and truncation, and
//! turning `leaving screen` / `entering screen` lines into screen-focus
//! changes. Any watcher failure leaves screen focus on.
//!
//! The pieces the binary wires together:
//!
//! - [`ScreenFocus`]: the shared, latest-write-wins state. The watcher and
//!   `SetScreenFocus` both call [`ScreenFocus::set`]; the engine drains the
//!   [`FocusChange`] receiver.
//! - [`KvmWatcher::spawn`]: starts the watcher thread when
//!   `screen_focus.watch` is on (when it is off, the binary does not spawn
//!   it and screen focus is driven by `SetScreenFocus` alone).
//! - [`WatchEvent`]: what the watcher is doing. The crate does not log;
//!   the binary logs each [`WatchEvent::Failed`] as its one line.
//!
//! When the watcher attaches to a log it takes the current state from the
//! log's tail (the last leaving or entering line since the last
//! `started server` line), so a cabbie started while the pointer is on
//! another machine stops remapping at once. After that only new lines
//! count. Log sources and formats are listed in `LOGS.md`.

use std::time::Duration;

mod clock;
mod error;
mod focus;
mod follow;
mod line;
mod procfs;
mod product;
mod runner;
mod select;
mod watcher;

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod testutil;

pub use clock::{Clock, SystemClock};
pub use error::{Rejection, WatchError};
pub use focus::{FocusChange, FocusSource, ScreenFocus};
pub use jiff::tz::TimeZone;
pub use product::{Product, Role};
pub use watcher::{KvmWatcher, WatchEvent, WatcherConfig};

/// A candidate log whose newest timestamped entry is older than this is
/// ignored when choosing which log to follow.
pub const LOG_STALE_AFTER: Duration = Duration::from_secs(8 * 60 * 60);

/// Reports whether a log whose newest entry is `age` old should be ignored.
/// A log is stale only when it is *more* than [`LOG_STALE_AFTER`] old.
pub fn is_stale(age: Duration) -> bool {
    age > LOG_STALE_AFTER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_threshold_is_eight_hours() {
        assert_eq!(LOG_STALE_AFTER, Duration::from_secs(28_800));
    }

    #[test]
    fn fresh_logs_are_not_stale() {
        assert!(!is_stale(Duration::ZERO));
        assert!(!is_stale(Duration::from_secs(60)));
    }

    #[test]
    fn exactly_eight_hours_is_not_stale() {
        assert!(!is_stale(LOG_STALE_AFTER));
    }

    #[test]
    fn just_over_eight_hours_is_stale() {
        assert!(is_stale(LOG_STALE_AFTER + Duration::from_nanos(1)));
        assert!(is_stale(Duration::MAX));
    }
}
