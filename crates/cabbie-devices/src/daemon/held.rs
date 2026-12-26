//! Keyboards opened with a key or button down (R-X-B-1).
//!
//! Grabbing a keyboard while something on it is down would leave that key
//! down on the desktop: the grab sends the desktop no release, and the
//! physical release then reaches only cabbie. So such a keyboard is opened
//! without a grab ([`Opened::Held`](crate::daemon::Opened::Held)), as
//! [`DeviceState::AwaitingRelease`]. Its events go to the desktop as
//! usual, and cabbie does not act on them: the engine never sees a key
//! from it. Its reader grabs it at the first `SYN_REPORT` after which
//! nothing on it is down, and reports
//! [`DeviceMsg::Grabbed`](crate::daemon::DeviceMsg::Grabbed); only then is
//! it added to the engine, as if it had been grabbed at once. Nothing
//! blocks meanwhile: a key held for good (a stuck key) leaves the keyboard
//! waiting, which the log says once, when it is opened.
//!
//! Disabling, removing, reloading or shutting down while it waits closes it
//! like any open device; there is no grab to release, and its reader
//! stops. A grab message from a reader closed since is recognized by its
//! serial and ignored.

use cabbie_core::DeviceId;

use crate::classify::Handling;
use crate::daemon::{Daemon, DeviceState, Leds, Remapper};
use crate::linux::translate::Kind;

impl<R: Remapper> Daemon<R> {
    /// Record `i` was opened held, its reader reporting with `serial`.
    pub(super) fn await_release(&mut self, i: usize, serial: u64) {
        let r = &mut self.records[i];
        log::info!(
            "{} ({}) has a key or button down; grabbing it once everything on it is released",
            r.facts.name,
            r.event
        );
        r.state = DeviceState::AwaitingRelease { serial };
    }

    /// How many keyboards are open and waiting for their keys to be
    /// released.
    pub(super) fn awaiting_release(&self) -> usize {
        self.records
            .iter()
            .filter(|r| matches!(r.state, DeviceState::AwaitingRelease { .. }))
            .count()
    }

    /// The record waiting on `dev`'s reader with `serial`, if it still is.
    fn awaiting(&self, dev: DeviceId, serial: u64) -> Option<usize> {
        let state = DeviceState::AwaitingRelease { serial };
        self.records
            .iter()
            .position(|r| r.id == dev && r.state == state)
    }

    /// `dev`'s reader grabbed it.
    pub(super) fn grab_done(&mut self, dev: DeviceId, serial: u64, leds: Option<Leds>) {
        let Some(i) = self.awaiting(dev, serial) else {
            return; // closed since; that reader is gone
        };
        match self.records[i].classified.handling {
            Handling::Grab { forward_pointer } => {
                self.opened(i, Kind::Keyboard { forward_pointer }, leds);
            }
            // A reload that changes the handling closes and reopens the
            // device, so this does not happen; if it did, let go.
            Handling::Watch | Handling::Leave => {
                self.close(i);
                self.records[i].state = DeviceState::Left;
            }
        }
    }

    /// `dev`'s reader could not grab it, and has stopped.
    pub(super) fn grab_failed(&mut self, dev: DeviceId, serial: u64, busy: bool, error: &str) {
        let Some(i) = self.awaiting(dev, serial) else {
            return;
        };
        self.close(i);
        if busy {
            self.busy(i);
        } else {
            let r = &mut self.records[i];
            log::warn!(
                "{} ({}): grabbing it failed: {error}",
                r.facts.name,
                r.event
            );
            r.state = DeviceState::Failed(error.to_owned());
        }
    }
}
