//! AT-SPI client: a GTK4 window's actions, read live through the
//! accessibility bus, and run by name (plan item A1; findings F2, P0.6).
//!
//! ```text
//! let atspi = AtspiClient::new(session_conn.clone());
//! let win = WindowInfo { window_id, pid, app_id, title };
//! atspi.focus_in(&win).await?;              // on every FocusChanged: walk
//! let snap = atspi.actions(&win).await?;     // on menu open: cheap re-read
//! snap.has("win.open");                      // present = enabled (F2)
//! atspi.activate(&win, "win.open").await?;   // on activate
//! atspi.forget(pid, window_id).await;        // on window close
//! ```
//!
//! - Widget-scoped actions (`clipboard.*`, `selection.*`, `text.*`, ...;
//!   `focus.rs`) run only on the focused widget or its ancestors, never on
//!   a sibling that happens to list them; with no focused node listing one,
//!   it is not offered and the item's keystroke runs. One offered but
//!   refused at activation because the window lacks the keyboard or the
//!   focus moved is `AtspiError::NotOnFocus`: send the keystroke then too.
//! - Presence in the list means enabled, except where
//!   `presence_means_enabled` says otherwise (`clipboard.cut/copy`).
//! - Only GAction-style names (`group.name`) are collected; GTK widget
//!   activations such as `click` are counted in `skipped` and left out.
//! - The module only reads (plus DoAction). It never sets
//!   `org.a11y.Status.IsEnabled` or `toolkit-accessibility`.
//!
//! This module depends on nothing else in the crate, so integration tests
//! can include it with `#[path]`.

mod actions;
mod activate;
mod bus;
mod cache;
mod client;
// Crate-visible for the timer tests (`tests/timers.rs`).
pub(crate) mod deadline;
mod ensure;
mod focus;
pub mod gtk3;
mod map;
mod refocus;
mod tree;
mod walk;

use std::fmt;

pub use actions::{presence_means_enabled, ActionLoc, ActionSnapshot, NodeInfo, ReadTiming};
pub use bus::ZbusTree;
pub use cache::MAX_WINDOWS;
pub use client::{Activated, AtspiClient};
pub use deadline::Timeouts;
pub use focus::{is_widget_scoped, WIDGET_GROUPS};
pub use map::WindowInfo;
pub use tree::{CallError, NodeRef, Tree, STATE_ACTIVE, STATE_FOCUSED};
pub use walk::{Limits, WalkStats};

#[cfg(test)]
pub(crate) use focus::Focus;
#[cfg(test)]
pub(crate) use tree::{IFACE_ACTION, ROLE_FRAME};
#[cfg(test)]
pub(crate) use {actions::union, map::find_apps, map::find_frame, walk::is_gaction_name};
#[cfg(test)]
pub(crate) use {bus::classify, tree::classify_error_name, walk::walk};

/// Why a window's actions could not be read or run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtspiError {
    /// The accessibility bus is unreachable, or the connection failed
    /// (dropped; the next call reconnects).
    Bus(String),
    /// No application on the registry belongs to the window's pid. An app
    /// of another process is never taken instead, whatever its name. Not
    /// every toolkit connects: GTK3 does, Electron with accessibility off
    /// barely does, GTK4 with `GTK_A11Y=none` does not.
    NoApp { pid: u32, app_id: String },
    /// The application has no frame for the window: it has only dialogs,
    /// is still starting, or the focused window is one of its dialogs
    /// (a non-frame toplevel titled like the window).
    NoFrame,
    /// Several frames and the title picks out none or more than one.
    AmbiguousFrame {
        title: String,
        frames: usize,
        title_matches: usize,
    },
    /// No cached node lists the action now: disabled, or not this window's.
    ActionAbsent(String),
    /// DoAction answered false.
    ActionRefused(String),
    /// A call on the app failed in a way a re-walk does not fix.
    Call(String),
    /// The window's nodes kept vanishing across a fresh walk.
    WindowChanged,
    /// The app did not answer within `Timeouts` (250 ms per read, 1.5 s for
    /// DoAction). The source is missing for this call; nothing is dropped
    /// or reconnected, and the next call tries again. A DoAction that timed
    /// out may still have run; it is not retried.
    Timeout(String),
    /// A widget-scoped action (`focus.rs`) was not sent, though the menu
    /// may have offered it: the window has not got the keyboard back, or
    /// the focus has moved off the widget that offered it (`FocusRefusal`).
    /// Nothing ran. The integrator sends the menu item's keystroke instead
    /// (findings A1-11; an exception to design.md L1-4, where an absent
    /// action is a disabled item): the keystroke reaches the widget GTK
    /// has focused, as GTK runs the action itself, so the fallback is safe.
    NotOnFocus { action: String, why: FocusRefusal },
}

/// Why a widget-scoped action was not sent (`AtspiError::NotOnFocus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusRefusal {
    /// The window did not get the keyboard back within
    /// `Timeouts::active_wait`. GTK would ignore the action (DoAction
    /// answers true and nothing happens).
    WindowInactive,
    /// The focus moved inside the window since the capture the menu was
    /// read with, and no node on the new focus chain lists the action.
    FocusMoved,
}

impl fmt::Display for AtspiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AtspiError::Bus(m) => write!(f, "accessibility bus: {m}"),
            AtspiError::NoApp { pid, app_id } => {
                write!(f, "no AT-SPI application for pid {pid} (app id {app_id:?})")
            }
            AtspiError::NoFrame => write!(f, "the application has no frame"),
            AtspiError::AmbiguousFrame {
                title,
                frames,
                title_matches,
            } => write!(
                f,
                "{frames} frames, {title_matches} titled {title:?}: not guessing which"
            ),
            AtspiError::ActionAbsent(n) => write!(f, "action {n} is not available now"),
            AtspiError::ActionRefused(n) => write!(f, "the app refused action {n}"),
            AtspiError::Call(m) => write!(f, "{m}"),
            AtspiError::WindowChanged => write!(f, "the window's accessible tree keeps changing"),
            AtspiError::Timeout(m) => write!(f, "the app did not answer in time: {m}"),
            AtspiError::NotOnFocus { action, why } => match why {
                FocusRefusal::WindowInactive => write!(
                    f,
                    "{action} needs the window to have the keyboard, and it does not"
                ),
                FocusRefusal::FocusMoved => write!(
                    f,
                    "{action} is not offered where the focus is now (it moved)"
                ),
            },
        }
    }
}

impl std::error::Error for AtspiError {}
