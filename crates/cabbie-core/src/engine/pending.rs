//! Keys that wait to resolve: tap-and-hold (multipurpose) keys and
//! multitap entries.
//!
//! - A multipurpose key resolves as its tap when released alone, and as
//!   its hold when another key goes down or its `multipurpose` timeout
//!   passes. One whose hold is a modifier also resolves as its hold on a
//!   pointer button press or the wheel (keys.md, Pointer awareness:
//!   Cmd-click has to arrive as Ctrl-click); motion does not decide it.
//! - A multitap entry counts presses of the same entry. It fires the
//!   action for the count when another key goes down, when the count
//!   reaches the number of actions, or when `tap_interval` passes after
//!   the last tap.
//!
//! A press of the pending multitap entry sooner than `min_tap_delay` after
//! the last one does not count. A tap-and-hold key that resolves as a role
//! is then suspended like any role key, from the moment it was pressed.
//! The deadlines are in `deadline`.

use std::sync::Arc;
use std::time::Instant;

use cabbie_config::{Action, InputCombo, Key, ModTarget};

use super::held::{Held, HeldAs};
use super::{DeviceId, Engine};
use crate::output::{KeyValue, Output, Source};
use crate::roles::{Assignment, is_modifier};
use crate::trace::Decision;

/// A multitap entry waiting for more taps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tapping {
    pub(crate) device: DeviceId,
    pub(crate) keymap: usize,
    pub(crate) combo: InputCombo,
    /// The input key (after modmaps), for `"pass"`.
    pub(crate) key: Key,
    pub(crate) count: usize,
    pub(crate) last: Instant,
}

/// The action a multitap fires after `taps` taps: the last one when there
/// are more taps than actions.
pub fn multitap_action(actions: &[Action], taps: usize) -> &Action {
    &actions[taps.clamp(1, actions.len()) - 1]
}

impl Engine {
    fn multitap_len(&self, t: &Tapping) -> usize {
        match self.config.keymaps()[t.keymap].get(&t.combo) {
            Some(Action::Multitap(items)) => items.len(),
            _ => 1,
        }
    }

    /// Another press of the pending multitap entry.
    pub(crate) fn tap_again(&mut self, at: Instant, out: &mut Output) {
        let Some(t) = &mut self.tapping else { return };
        t.count += 1;
        t.last = at;
        let t = *t;
        if t.count >= self.multitap_len(&t) {
            self.resolve_tapping(out);
        }
    }

    /// Fires the pending multitap, if any, for its count.
    pub(crate) fn resolve_tapping(&mut self, out: &mut Output) {
        let Some(t) = self.tapping.take() else { return };
        let config = Arc::clone(&self.config);
        let Some(Action::Multitap(items)) = config.keymaps()[t.keymap].get(&t.combo) else {
            return;
        };
        self.record(Decision::Multitap {
            keymap: t.keymap,
            combo: t.combo,
            taps: t.count,
        });
        self.set_this_press.fill(false);
        let passed = self.run(multitap_action(items, t.count), t.key, out);
        if passed {
            // The taps are over, so a passed key comes straight back up.
            self.put(t.key, KeyValue::Release, Source::Passthrough, out);
        }
        self.settle(Source::Synthetic, out);
        self.end_press();
    }

    /// Resolves held tap-and-hold key number `i` as its hold.
    pub(crate) fn resolve_hold(&mut self, i: usize, out: &mut Output) {
        let h = self.held[i];
        let HeldAs::Pending { mp, modmap } = h.what else {
            return;
        };
        self.record(Decision::Modmap {
            modmap,
            key: h.key,
            target: mp.hold,
        });
        self.held.remove(i);
        let Some(dev) = self.device_index(h.device) else {
            return;
        };
        match mp.hold {
            ModTarget::Role(r) => {
                let role = Assignment::for_role(r, self.settings.multi_lang);
                let what = HeldAs::role(role);
                self.held.insert(i, Held { what, ..h });
                self.role_held(h.device, h.key, out);
            }
            ModTarget::Raw(k) => {
                self.put(k, KeyValue::Press, Source::Passthrough, out);
                let what = HeldAs::Raw { key: k };
                self.held.insert(i, Held { what, ..h });
                self.modifiers_changed(true, out);
            }
            ModTarget::Key(k) => self.after_modmap(dev, h.key, k, h.since, out),
        }
    }

    /// Resolves every pending tap-and-hold key as its hold (another key
    /// went down).
    pub(crate) fn resolve_holds(&mut self, out: &mut Output) {
        while let Some(i) = self
            .held
            .iter()
            .position(|h| matches!(h.what, HeldAs::Pending { .. }))
        {
            self.resolve_hold(i, out);
        }
    }

    /// Resolves every pending tap-and-hold key as its hold because a key
    /// is being pressed, and returns whether that changed the modifiers.
    ///
    /// The change is not handled here (keys.md, Key repeat): a key going
    /// down ends any repeat and any held chord itself, so a repeating key
    /// is not evaluated again for a change that same press makes. If the
    /// press turns out to be a modifier or another undecided key, it
    /// handles the change then.
    pub(crate) fn resolve_holds_for_press(&mut self, out: &mut Output) -> bool {
        self.deferred_change = Some(false);
        self.resolve_holds(out);
        self.deferred_change.take() == Some(true)
    }

    /// Resolves every pending tap-and-hold key whose hold is a modifier (a
    /// role, a raw key or a modifier key) as its hold (a pointer button
    /// press or the wheel).
    pub(crate) fn resolve_modifier_holds(&mut self, out: &mut Output) {
        while let Some(i) = self
            .held
            .iter()
            .position(|h| matches!(h.what, HeldAs::Pending { mp, .. } if holds_modifier(mp.hold)))
        {
            self.resolve_hold(i, out);
        }
    }
}

/// Whether a tap-and-hold key holding as `hold` holds a modifier.
fn holds_modifier(hold: ModTarget) -> bool {
    match hold {
        ModTarget::Role(_) | ModTarget::Raw(_) => true,
        ModTarget::Key(k) => is_modifier(k),
    }
}
