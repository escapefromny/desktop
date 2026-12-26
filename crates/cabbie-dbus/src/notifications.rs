//! Desktop notifications through `org.freedesktop.Notifications` (keys.md,
//! Features and settings, Lifecycle, Errors and edge cases).
//!
//! The engine and the config watcher decide when to notify; this module
//! builds the messages ([`Notification`]), talks to the notification
//! daemon ([`BusClient`], behind [`NotificationClient`]) and does it off
//! the caller's thread ([`Notifier`]), so the key path never waits on the
//! bus. Without a notification daemon, notifications are dropped and the
//! failure is logged once.
//!
//! ```no_run
//! # use std::sync::Arc;
//! # fn run(log: cabbie_dbus::Log) -> zbus::Result<()> {
//! use cabbie_dbus::notifications::{BusClient, Notification, Notifier};
//!
//! let notifier = Notifier::spawn(BusClient::session()?, log);
//! notifier.send(Notification::capslock(true));
//! notifier.ibus_missing(); // shown once per session, however often called
//! # Ok(()) }
//! ```

mod client;
mod notifier;

pub use client::{APP_NAME, BusClient, NOTIFY_TIMEOUT, NotificationClient};
pub use notifier::Notifier;

use crate::status::{DeviceStatus, Report, Status};

/// What a notification is about. A new notification of a kind replaces
/// the one before it on screen, except for [`Kind::Text`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    CapsLock,
    NumLock,
    ForcedNumpad,
    ConfigError,
    IbusMissing,
    Diagnostics,
    /// The text of a `{ notify = "…" }` action.
    Text,
}

impl Kind {
    /// Whether `[notifications]` lets this kind through. The IBus warning,
    /// the diagnostics and `notify` actions are always shown: the user
    /// asked for the last two, and the first explains a broken key.
    pub fn enabled_in(self, settings: &cabbie_config::Notifications) -> bool {
        match self {
            Kind::CapsLock => settings.capslock,
            Kind::NumLock => settings.numlock,
            Kind::ForcedNumpad => settings.forced_numpad,
            Kind::ConfigError => settings.config_errors,
            Kind::IbusMissing | Kind::Diagnostics | Kind::Text => true,
        }
    }

    /// Whether a notification of this kind replaces the previous one.
    pub fn replaces_previous(self) -> bool {
        self != Kind::Text
    }
}

/// The `urgency` hint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Urgency {
    Low = 0,
    Normal = 1,
    Critical = 2,
}

/// One notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub kind: Kind,
    pub summary: String,
    pub body: String,
    pub urgency: Urgency,
    /// Shown but not kept in the notification list (the `transient`
    /// hint), for state changes that are stale a moment later.
    pub transient: bool,
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl Notification {
    fn new(kind: Kind, summary: impl Into<String>, body: impl Into<String>) -> Notification {
        Notification {
            kind,
            summary: summary.into(),
            body: body.into(),
            urgency: Urgency::Normal,
            transient: false,
        }
    }

    fn lock_state(kind: Kind, summary: String) -> Notification {
        Notification {
            urgency: Urgency::Low,
            transient: true,
            ..Notification::new(kind, summary, "")
        }
    }

    /// Caps Lock turned on or off.
    pub fn capslock(on: bool) -> Notification {
        Notification::lock_state(Kind::CapsLock, format!("Caps Lock {}", on_off(on)))
    }

    /// Num Lock turned on or off.
    pub fn numlock(on: bool) -> Notification {
        Notification::lock_state(Kind::NumLock, format!("Num Lock {}", on_off(on)))
    }

    /// The `forced_numpad` setting was toggled.
    pub fn forced_numpad(on: bool) -> Notification {
        let body = if on {
            "The keypad always types numbers, and Num Lock acts as Clear."
        } else {
            "The keypad follows Num Lock."
        };
        Notification {
            transient: true,
            ..Notification::new(
                Kind::ForcedNumpad,
                format!("Forced numpad {}", on_off(on)),
                body,
            )
        }
    }

    /// A config change was refused. `error` names the file, line and
    /// reason (`file:line:col: reason`); `more` is how many other errors
    /// the same load found.
    pub fn config_error(error: &str, more: usize) -> Notification {
        let mut body = error.to_owned();
        match more {
            0 => {}
            1 => body.push_str("\n(and 1 more error)"),
            n => body.push_str(&format!("\n(and {n} more errors)")),
        }
        body.push_str("\nThe last good config stays in use.");
        Notification {
            urgency: Urgency::Critical,
            ..Notification::new(Kind::ConfigError, "cabbie: config not loaded", body)
        }
    }

    /// IBus is not running, so `unicode` actions are skipped. Send it with
    /// [`Notifier::ibus_missing`], which shows it once per session.
    pub fn ibus_missing() -> Notification {
        Notification::new(
            Kind::IbusMissing,
            "cabbie: IBus is not running",
            "Option-key characters are skipped until IBus runs; Option acts as Alt.",
        )
    }

    /// The diagnostics double tap: the context report for `status`, about
    /// the key press from `device`.
    pub fn diagnostics(status: &Status, device: Option<&DeviceStatus>) -> Notification {
        let body = Report::new(status, device).to_string();
        Notification::new(Kind::Diagnostics, "cabbie context", body)
    }

    /// A `{ notify = "…" }` action's text.
    pub fn text(text: impl Into<String>) -> Notification {
        Notification::new(Kind::Text, text, "")
    }
}

#[cfg(test)]
mod tests;
