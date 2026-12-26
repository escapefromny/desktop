//! Pointer buttons forwarded for grabbed combo receivers, per receiver.
//!
//! Every receiver's buttons go out on the one output pointer. When a
//! receiver is closed (unplugged, disabled, reapplied by a reload) the
//! buttons it still holds are released on the desktop's behalf, but only
//! those no other receiver holds: a drag on another receiver goes on.

use cabbie_core::DeviceId;

use crate::daemon::{Daemon, RawEvent, Remapper};
use crate::facts::{Bits, EV_KEY};

/// Buttons held per receiver.
pub(super) type Forwarded = Vec<(DeviceId, Bits<12>)>;

impl<R: Remapper> Daemon<R> {
    /// Follows the buttons in a frame forwarded for `dev`.
    pub(super) fn track_forwarded(&mut self, dev: DeviceId, frame: &[RawEvent]) {
        for e in frame.iter().filter(|e| e.kind == EV_KEY) {
            let i = match self.forwarded.iter().position(|(d, _)| *d == dev) {
                Some(i) => i,
                None => {
                    self.forwarded.push((dev, Bits::default()));
                    self.forwarded.len() - 1
                }
            };
            let held = &mut self.forwarded[i].1;
            match e.value {
                0 => held.clear(e.code),
                1 => held.set(e.code),
                _ => {}
            }
        }
    }

    /// Forgets `dev`'s buttons, releasing on the output pointer each one
    /// no other receiver holds.
    pub(super) fn release_forwarded(&mut self, dev: DeviceId) {
        let Some(i) = self.forwarded.iter().position(|(d, _)| *d == dev) else {
            return;
        };
        let (_, mine) = self.forwarded.swap_remove(i);
        let releases: Vec<RawEvent> = mine
            .iter()
            .filter(|&code| !self.forwarded.iter().any(|(_, b)| b.has(code)))
            .map(|code| RawEvent {
                kind: EV_KEY,
                code,
                value: 0,
            })
            .collect();
        if releases.is_empty() {
            return;
        }
        if let Err(e) = self.parts.sink.pointer(&releases) {
            log::warn!("releasing forwarded pointer buttons: {e}");
        }
    }
}
