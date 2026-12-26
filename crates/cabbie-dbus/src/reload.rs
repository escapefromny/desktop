//! Config loading and hot reload (keys.md, Lifecycle): a valid change
//! applies from the next key press; an invalid one keeps the last good
//! config and sends one notification naming the file, line and reason.
//!
//! [`Reloader`] loads the trees through cabbie-config and decides whether
//! a failure is worth a notification. [`ConfigWatcher`] runs it on its own
//! thread whenever a file under the trees changes.
//!
//! ```no_run
//! # use std::path::PathBuf;
//! # use std::time::Duration;
//! # fn run(roots: Vec<PathBuf>, notifier: cabbie_dbus::notifications::Notifier,
//! #        log: cabbie_dbus::Log) -> Result<(), notify::Error> {
//! use cabbie_dbus::reload::{ConfigWatcher, Reload, Reloader};
//!
//! let mut reloader = Reloader::new(roots, Some(notifier));
//! let first = reloader.reload(); // startup: notifies on an invalid tree too
//! let watcher = ConfigWatcher::start(reloader, Duration::from_millis(250), log, |reload| {
//!     match reload {
//!         Reload::Loaded(config) => { /* hand to the engine; clear config_error */ }
//!         Reload::Failed { .. } => { /* keep the last good; set config_error */ }
//!     }
//! })?;
//! # Ok(()) }
//! ```

#[cfg(test)]
mod tests;
mod watch;

pub use watch::{ConfigWatcher, DEFAULT_DEBOUNCE};

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use cabbie_config::{Config, Errors};

use crate::notifications::{Kind, Notification, Notifier};

/// The outcome of one load.
pub enum Reload {
    /// The trees are valid: this config replaces the last one. It is
    /// shared, so the engine and diagnostics can hold it at once.
    Loaded(Arc<Config>),
    /// The trees are invalid: keep the last good config.
    Failed {
        errors: Errors,
        /// Whether this failure sent a notification. It does not when the
        /// same errors were already reported since the last good load, or
        /// when the last good config turns config-error notifications off.
        notified: bool,
    },
}

impl Reload {
    /// What `Status()` reports as `config_error` after this load: `None`
    /// once loaded, otherwise [`error_summary`] of the errors.
    pub fn config_error(&self) -> Option<String> {
        match self {
            Reload::Loaded(_) => None,
            Reload::Failed { errors, .. } => Some(error_summary(errors)),
        }
    }
}

impl fmt::Debug for Reload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reload::Loaded(_) => f.write_str("Loaded(..)"),
            Reload::Failed { errors, notified } => f
                .debug_struct("Failed")
                .field("errors", &errors.to_string())
                .field("notified", notified)
                .finish(),
        }
    }
}

/// The first error, as `file:line:col: reason` (or `file: reason` for an
/// error about a whole file). Errors come in file order, so this is the
/// one to fix first.
pub fn error_summary(errors: &Errors) -> String {
    errors.first().to_string()
}

/// Loads the config trees and notifies about refused changes, once each.
#[derive(Debug)]
pub struct Reloader {
    roots: Vec<PathBuf>,
    notifier: Option<Notifier>,
    /// Whether config errors are notified, from the last good config.
    notify_errors: bool,
    /// The errors last reported since the last good load.
    reported: Option<Errors>,
}

impl Reloader {
    /// A reloader for `roots`, lowest priority first (see
    /// [`cabbie_config::load`]). Without a notifier it only reports.
    pub fn new(roots: Vec<PathBuf>, notifier: Option<Notifier>) -> Reloader {
        Reloader {
            roots,
            notifier,
            notify_errors: cabbie_config::Notifications::default().config_errors,
            reported: None,
        }
    }

    /// The trees this reloader loads.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Loads the trees now. On failure, notifies unless these exact errors
    /// were already reported since the last good load.
    pub fn reload(&mut self) -> Reload {
        match cabbie_config::load(&self.roots) {
            Ok(config) => {
                self.reported = None;
                self.notify_errors = Kind::ConfigError.enabled_in(&config.notifications());
                Reload::Loaded(Arc::new(config))
            }
            Err(errors) => {
                let fresh = self.reported.as_ref() != Some(&errors);
                let notified = fresh && self.notify_errors && self.notifier.is_some();
                if let (true, Some(notifier)) = (notified, &self.notifier) {
                    let summary = error_summary(&errors);
                    notifier.send(Notification::config_error(&summary, errors.len() - 1));
                }
                self.reported = Some(errors.clone());
                Reload::Failed { errors, notified }
            }
        }
    }
}
