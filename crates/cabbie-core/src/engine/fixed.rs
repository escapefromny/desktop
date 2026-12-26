//! Keys config cannot remap (keys.md, Lifecycle; inventory gap G12).
//!
//! On every keyboard the engine knows, whatever the config, the screen
//! focus or the context:
//!
//! - **F16** is the emergency release: its press releases everything
//!   ([`Engine::release_all`]) and emits [`Effect::EmergencyDisable`].
//! - **F15** dumps diagnostics: its press emits
//!   [`Effect::DiagnosticsDump`].
//! - **Left Ctrl + Left Alt + Escape** held together on one keyboard for
//!   [`EMERGENCY_HOLD`] is the emergency release too. The three keys still
//!   do their usual job meanwhile; the hold is timed from the moment the
//!   last of them went down, and releasing any of them cancels it.
//!
//! F15 and F16 never reach modmaps or keymaps: their press, repeats and
//! release are all swallowed. These are physical keys, before modmaps, so
//! a key mapped *to* F15 or F16 is an ordinary key.

use std::time::Duration;

use cabbie_config::Key;

use super::{DeviceId, Engine};
use crate::output::{Effect, KeyValue, OutEvent, Output};

/// How long the emergency chord must be held.
pub const EMERGENCY_HOLD: Duration = Duration::from_secs(2);

const CTRL: u8 = 1;
const ALT: u8 = 2;
const ESC: u8 = 4;
const CHORD: u8 = CTRL | ALT | ESC;

impl Engine {
    /// Handles the fixed keys for one event. Returns whether the event is
    /// swallowed.
    pub(crate) fn fixed_key(
        &mut self,
        device: DeviceId,
        key: Key,
        value: KeyValue,
        out: &mut Output,
    ) -> bool {
        let Some(dev) = self.device_index(device) else {
            return false;
        };
        let bit = match key {
            Key::F16 => {
                if value == KeyValue::Press {
                    self.emergency_release(out);
                }
                return true;
            }
            Key::F15 => {
                if value == KeyValue::Press {
                    out.push(OutEvent::Effect(Effect::DiagnosticsDump));
                }
                return true;
            }
            Key::LEFTCTRL => CTRL,
            Key::LEFTALT => ALT,
            Key::ESC => ESC,
            _ => return false,
        };
        let d = &mut self.devices[dev];
        match value {
            KeyValue::Press => {
                d.fixed |= bit;
                if d.fixed == CHORD && self.emergency.is_none() {
                    self.emergency = Some((device, self.clock.now()));
                }
            }
            KeyValue::Release => {
                d.fixed &= !bit;
                if self.emergency.is_some_and(|(id, _)| id == device) {
                    self.emergency = None;
                }
            }
            KeyValue::Repeat => {}
        }
        false
    }

    /// Releases everything and asks the daemon to disable cabbie.
    pub(crate) fn emergency_release(&mut self, out: &mut Output) {
        self.release_all(out);
        out.push(OutEvent::Effect(Effect::EmergencyDisable));
    }
}
