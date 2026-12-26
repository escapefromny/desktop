//! Time-driven resolution. The daemon sleeps until
//! [`Engine::next_deadline`] (or the next input event, whichever comes
//! first), then calls [`Engine::tick`].
//!
//! The deadlines, each from the timeouts in effect for the key's device:
//!
//! - a pending multitap fires `tap_interval` after its last tap;
//! - a tap-and-hold key resolves as its hold `multipurpose` after its
//!   press;
//! - a suspended role key (not yet used by a key, not yet resumed) is
//!   emitted through its default output `suspend` after its press;
//! - Left Ctrl + Left Alt + Escape held together for 2 s is the emergency
//!   release (`fixed`).

use std::time::Instant;

use cabbie_config::TimeoutValues;

use super::held::HeldAs;
use super::{DeviceId, Engine, fixed};
use crate::output::{Output, Source};

impl Engine {
    /// The timeouts in effect for keys from `device`: the overrides whose
    /// focus-dependent parts held when its lists were built, tested now
    /// for their per-key parts (NumLock, CapsLock, state), or the global
    /// values for a device the engine does not know.
    pub(crate) fn timeouts_for(&self, device: DeviceId) -> TimeoutValues {
        let timeouts = self.config.timeouts();
        match self.devices.iter().find(|d| d.id == device) {
            Some(d) => timeouts.resolve_indexed(|i, cond| {
                d.timeout_overrides.contains(&i) && self.dynamic_match(cond)
            }),
            None => timeouts.global(),
        }
    }

    /// When the role key held as `what` since `since` on `device` times
    /// out, if it is suspended.
    fn suspend_deadline(&self, device: DeviceId, since: Instant, what: HeldAs) -> Option<Instant> {
        match what {
            HeldAs::Role {
                used: false,
                resumed: false,
                ..
            } => Some(since + self.timeouts_for(device).suspend),
            _ => None,
        }
    }

    /// When something pending resolves on its own, if anything is pending.
    pub fn next_deadline(&self) -> Option<Instant> {
        let tap = self
            .tapping
            .map(|t| t.last + self.timeouts_for(t.device).tap_interval);
        let held = self.held.iter().filter_map(|h| match h.what {
            HeldAs::Pending { .. } => Some(h.since + self.timeouts_for(h.device).multipurpose),
            what => self.suspend_deadline(h.device, h.since, what),
        });
        let emergency = self.emergency.map(|(_, at)| at + fixed::EMERGENCY_HOLD);
        tap.into_iter().chain(held).chain(emergency).min()
    }

    /// Resolves whatever is pending whose time has come.
    pub fn tick(&mut self, out: &mut Output) {
        let now = self.now();
        if let Some((_, at)) = self.emergency
            && now >= at + fixed::EMERGENCY_HOLD
        {
            self.emergency_release(out);
            return;
        }
        if let Some(t) = self.tapping
            && now >= t.last + self.timeouts_for(t.device).tap_interval
        {
            self.resolve_tapping(out);
        }
        while let Some(i) = self.held.iter().position(|h| {
            matches!(h.what, HeldAs::Pending { .. })
                && now >= h.since + self.timeouts_for(h.device).multipurpose
        }) {
            self.resolve_hold(i, out);
        }
        let mut resumed = false;
        for i in 0..self.held.len() {
            let h = self.held[i];
            if self
                .suspend_deadline(h.device, h.since, h.what)
                .is_some_and(|at| now >= at)
                && let HeldAs::Role { resumed: r, .. } = &mut self.held[i].what
            {
                *r = true;
                resumed = true;
            }
        }
        if resumed {
            self.rest(Source::Passthrough, out);
        }
    }

    /// Resolves everything pending now, as if its time had come: the
    /// multitap fires for its count and tap-and-hold keys become holds.
    /// Suspended roles stay suspended, and the emergency release does not
    /// fire.
    pub fn flush(&mut self, out: &mut Output) {
        self.resolve_tapping(out);
        self.resolve_holds(out);
    }
}
