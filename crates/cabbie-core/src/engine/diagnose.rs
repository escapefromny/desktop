//! The diagnostics double tap (keys.md, Lifecycle): double-tapping
//! Shift-Option-Cmd-I emits the `diagnostics` builtin, and a single tap
//! passes through as the role defaults make it (Shift-Alt-Ctrl-I).
//!
//! It sits under every keymap, so an entry for the combo wins. The first
//! tap goes out at once, so a single tap is never delayed. A second tap of
//! the combo on the same keyboard within `tap_interval` is swallowed and
//! emits the builtin instead. As with a multitap, a tap sooner than
//! `min_tap_delay` after the first one does not count (it passes through
//! and the first tap still stands), and any other key in between starts
//! over.

use std::sync::LazyLock;
use std::time::Instant;

use cabbie_config::{Builtin, InputCombo, Key};

use super::held::Mask;
use super::{DeviceId, Engine};
use crate::output::{Effect, OutEvent, Output, Source};

/// The combo, as a keymap would write it.
pub const DIAGNOSTICS_COMBO: &str = "Shift-Option-Cmd-I";

static COMBO: LazyLock<InputCombo> =
    LazyLock::new(|| DIAGNOSTICS_COMBO.parse().expect("a valid input combo"));

impl Engine {
    /// A press of `key` that no keymap took. Returns whether it was the
    /// second tap of the diagnostics combo, which emitted the builtin and
    /// is swallowed; otherwise the press goes out through the defaults.
    pub(crate) fn diagnostics_tap(
        &mut self,
        device: DeviceId,
        key: Key,
        since: Instant,
        out: &mut Output,
    ) -> bool {
        let mut candidates = [InputCombo::bare(key); 16];
        let n = Mask::of(&self.held).candidates(key, &mut candidates);
        if !candidates[..n].contains(&COMBO) {
            self.diagnostics_at = None;
            return false;
        }
        let t = self.timeouts_for(device);
        match self.diagnostics_at {
            Some((d, at)) if d == device && since < at + t.min_tap_delay => false,
            Some((d, at)) if d == device && since <= at + t.tap_interval => {
                self.diagnostics_at = None;
                out.push(OutEvent::Effect(Effect::Builtin(Builtin::Diagnostics)));
                self.settle(Source::Synthetic, out);
                true
            }
            _ => {
                self.diagnostics_at = Some((device, since));
                false
            }
        }
    }
}
