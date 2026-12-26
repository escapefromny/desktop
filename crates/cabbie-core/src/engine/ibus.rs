//! IBus not running (keys.md, Errors and edge cases): `unicode` actions
//! are skipped, and their key falls through to the role defaults, so
//! Option plus the key goes out as Alt plus the key. That is decided once
//! per action, in the state it starts in; a `unicode` element that the
//! action itself selects only midway is skipped alone (`emit`). Every skip
//! is reported as [`crate::Effect::UnicodeSkipped`]. The daemon watches
//! IBus and tells the engine, and logs and notifies on the first skip of a
//! session.

use cabbie_config::{Action, StateValue};

use super::Engine;

impl Engine {
    /// Tells the engine whether IBus is running. It is assumed running
    /// until told otherwise, and a reload keeps what it was told.
    pub fn set_ibus_running(&mut self, running: bool) {
        self.ibus = running;
    }

    pub fn ibus_running(&self) -> bool {
        self.ibus
    }

    /// Whether `action` would type through IBus Unicode entry now: it is a
    /// `unicode` action, a sequence holding one at any depth, or a latch
    /// whose branch for the current state is one of these. A multitap is
    /// asked about the element its tap count selects, when it resolves.
    pub(crate) fn types_unicode(&self, action: &Action) -> bool {
        match action {
            Action::Unicode(_) => true,
            Action::Sequence(items) => items.iter().any(|a| self.types_unicode(a)),
            Action::Latch { var, on, off, .. } => {
                let on_now = self.state[var.index()] == StateValue::Bool(true);
                self.types_unicode(if on_now { on } else { off })
            }
            _ => false,
        }
    }
}
