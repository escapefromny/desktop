//! Keys coming up, and letting go of the output (keys.md, Output and
//! Lifecycle; Errors and edge cases): a released key, a modifier change
//! under a held chord or a repeating key, a removed keyboard, a focus
//! change mid-chord, and
//! [`Engine::release_all`] for disabling, screen-focus transitions and
//! shutdown.

use cabbie_config::{Key, ModTarget};

use super::held::HeldAs;
use super::mods::ModKeys;
use super::{DeviceId, Engine};
use crate::output::{KeyValue, Output, Source};
use crate::roles::is_modifier;
use crate::trace::Decision;

impl Engine {
    /// A key comes up. `tap` is false when the key is dropped rather than
    /// released by the user (device removal): a lone role key then emits
    /// no tap, and a held chord is not evaluated again.
    pub(crate) fn release(&mut self, device: DeviceId, key: Key, tap: bool, out: &mut Output) {
        let Some(i) = self.find_held(device, key) else {
            return; // pressed before cabbie saw it, so never on the output
        };
        let h = self.held.remove(i);
        match h.what {
            HeldAs::Role {
                role,
                used,
                resumed,
                ..
            } => {
                if self.unbind_if_released() {
                    self.settle(Source::Synthetic, out);
                }
                self.modifiers_changed(tap, out);
                self.settle(Source::Passthrough, out);
                let lone = tap && !used && !resumed;
                if let Some(k) = role.default_output(self.context).filter(|_| lone)
                    && !self.pressed.is_down(k)
                {
                    self.put(k, KeyValue::Press, Source::Passthrough, out);
                    self.put(k, KeyValue::Release, Source::Passthrough, out);
                }
            }
            HeldAs::Raw { key } => {
                // A remap may have lifted it already.
                self.lift(key, Source::Passthrough, out);
                self.modifiers_changed(tap, out);
            }
            HeldAs::Key { out: Some(k), .. } => self.lift(k, Source::Passthrough, out),
            HeldAs::Key { out: None, .. } => {}
            HeldAs::Chord { out: k, .. } => {
                self.lift(k, Source::Synthetic, out);
                self.settle(Source::Synthetic, out);
            }
            HeldAs::Pending { mp, modmap } if tap => {
                let Some(dev) = self.device_index(device) else {
                    return;
                };
                self.record(Decision::Modmap {
                    modmap,
                    key,
                    target: ModTarget::Key(mp.tap),
                });
                self.key_down(dev, key, mp.tap, h.since, out);
                self.release(device, key, true, out);
            }
            HeldAs::Pending { .. } => {}
        }
    }

    /// Ends the held chord, if any: its output key comes up, the
    /// modifiers settle, and its input key stays held as consumed.
    pub(crate) fn end_chord(&mut self, out: &mut Output) {
        let Some(i) = self.chord_index() else { return };
        let HeldAs::Chord { out: k, .. } = self.held[i].what else {
            return;
        };
        self.held[i].what = HeldAs::key(None);
        self.lift(k, Source::Synthetic, out);
        self.settle(Source::Synthetic, out);
    }

    fn chord_index(&self) -> Option<usize> {
        self.held
            .iter()
            .position(|h| matches!(h.what, HeldAs::Chord { .. }))
    }

    /// A modifier went down or up (keys.md, Key repeat). A held chord's
    /// output is released; if its input key was repeating and `again`,
    /// the key is evaluated again as a fresh press with the new modifiers.
    /// A key that went out through the defaults and is repeating is, if
    /// `again`, released and evaluated again the same way.
    ///
    /// While a press resolves pending tap-and-hold keys, the change is only
    /// noted, for the press to handle (`pending`).
    pub(crate) fn modifiers_changed(&mut self, again: bool, out: &mut Output) {
        if let Some(changed) = &mut self.deferred_change {
            *changed = true;
            return;
        }
        let Some(i) = self.chord_index() else {
            if again {
                self.press_repeating_again(out);
            }
            return;
        };
        let h = self.held[i];
        let HeldAs::Chord { key, repeating, .. } = h.what else {
            return;
        };
        self.end_chord(out);
        if again
            && repeating
            && let Some(dev) = self.device_index(h.device)
        {
            self.held.remove(i);
            let now = self.now();
            self.key_down(dev, h.key, key, now, out);
        }
    }

    /// Releases the repeating key that went out through the defaults, if
    /// any, and evaluates it again as a fresh press.
    fn press_repeating_again(&mut self, out: &mut Output) {
        let Some(i) = self.held.iter().position(|h| {
            matches!(
                h.what,
                HeldAs::Key {
                    out: Some(_),
                    repeating: true
                }
            )
        }) else {
            return;
        };
        let h = self.held[i];
        let HeldAs::Key { out: Some(k), .. } = h.what else {
            return;
        };
        let Some(dev) = self.device_index(h.device) else {
            return; // an unknown keyboard's keys pass through untouched
        };
        self.held.remove(i);
        self.lift(k, Source::Passthrough, out);
        let now = self.now();
        self.key_down(dev, h.key, k, now, out);
    }

    /// Forgets a keyboard (it was unplugged). Every key held on it is
    /// released without taps, and its pending multitap and emergency
    /// release are dropped.
    pub fn remove_device(&mut self, id: DeviceId, out: &mut Output) {
        while let Some(h) = self.held.iter().rev().find(|h| h.device == id) {
            let key = h.key;
            self.release(id, key, false, out);
        }
        if self.tapping.is_some_and(|t| t.device == id) {
            self.tapping = None;
        }
        if self.emergency.is_some_and(|(d, _)| d == id) {
            self.emergency = None;
        }
        self.devices.retain(|d| d.id != id);
        if self.last_device == Some(id) {
            self.last_device = None;
        }
    }

    /// Releases every output key that is down and forgets every input key
    /// held, any pending multitap, bind or emergency release. Keys still
    /// physically down are ignored until pressed again.
    ///
    /// The daemon calls this on `SetEnabled(false)`, SIGTERM, SIGINT and
    /// panic, before writing the result and letting go of the devices. The
    /// engine calls it itself on a screen-focus transition and an
    /// emergency release.
    pub fn release_all(&mut self, out: &mut Output) {
        self.held.clear();
        self.tapping = None;
        self.bound = ModKeys::EMPTY;
        self.emergency = None;
        for d in &mut self.devices {
            d.fixed = 0;
        }
        self.release_output(out);
    }

    /// A focus change mid-chord: every output key comes up, and the held
    /// keys stay held but drive nothing until pressed again. Roles count
    /// as used (no lone tap, no suspend timeout) and come back down
    /// through the role defaults or pointer activity; a pending multitap
    /// and any bind are dropped.
    pub(crate) fn lift_all(&mut self, out: &mut Output) {
        self.tapping = None;
        self.bound = ModKeys::EMPTY;
        for h in &mut self.held {
            match &mut h.what {
                HeldAs::Role { used, binds, .. } => {
                    *used = true;
                    *binds = false;
                }
                HeldAs::Key { out, .. } => *out = None,
                HeldAs::Chord { .. } => h.what = HeldAs::key(None),
                HeldAs::Raw { .. } | HeldAs::Pending { .. } => {}
            }
        }
        self.release_output(out);
    }

    /// Releases every output key that is down: other keys first, then the
    /// modifiers.
    fn release_output(&mut self, out: &mut Output) {
        for modifiers in [false, true] {
            for k in Key::all() {
                if is_modifier(k) == modifiers && self.pressed.is_down(k) {
                    self.put(k, KeyValue::Release, Source::Passthrough, out);
                }
            }
        }
    }
}
