//! The pipeline for one key press (keys.md, Pipeline): modmaps, then
//! roles, then keymaps, then output.
//!
//! Role keys are held back (suspended) until a non-modifier key decides
//! what they mean, their suspend timeout passes, pointer activity resumes
//! them (`suspend`), or they are released alone, which emits a tap of
//! their default output (`release`).

use std::sync::Arc;
use std::time::Instant;

use cabbie_config::{Action, Key, ModTarget, ModmapKind, StateValue};

use super::active::Found;
use super::held::{Held, HeldAs, Mask};
use super::pending::Tapping;
use super::{DeviceId, Engine};
use crate::output::{KeyValue, Output, Source};
use crate::roles::{Assignment, is_modifier, role_of};
use crate::trace::Decision;

impl Engine {
    /// Feeds one key event from `device` and appends what it produces to
    /// `out`. Events from a device that was never added pass through.
    pub fn key(&mut self, device: DeviceId, key: Key, value: KeyValue, out: &mut Output) {
        if self.fixed_key(device, key, value, out) {
            return;
        }
        match value {
            KeyValue::Press => self.press(device, key, out),
            KeyValue::Release => self.release(device, key, true, out),
            KeyValue::Repeat => self.repeat(device, key, out),
        }
    }

    /// An input repeat (keys.md, Key repeat): a key that went out through
    /// the defaults or a modmap repeats its output; a held chord marks
    /// itself repeating and drops it (the compositor repeats the held
    /// output); anything an action consumed drops it.
    fn repeat(&mut self, device: DeviceId, key: Key, out: &mut Output) {
        let Some(i) = self.find_held(device, key) else {
            return;
        };
        match &mut self.held[i].what {
            // Unless something else lifted the output key since.
            HeldAs::Key {
                out: Some(k),
                repeating,
            } if self.pressed.is_down(*k) => {
                let k = *k;
                *repeating = true;
                self.put(k, KeyValue::Repeat, Source::Passthrough, out);
            }
            HeldAs::Chord { repeating, .. } => *repeating = true,
            _ => {}
        }
    }

    pub(crate) fn find_held(&self, device: DeviceId, key: Key) -> Option<usize> {
        self.held
            .iter()
            .position(|h| h.device == device && h.key == key)
    }

    pub(crate) fn device_index(&self, device: DeviceId) -> Option<usize> {
        self.devices.iter().position(|d| d.id == device)
    }

    pub(crate) fn hold(&mut self, device: DeviceId, key: Key, since: Instant, what: HeldAs) {
        self.held.push(Held {
            device,
            key,
            since,
            what,
        });
    }

    fn press(&mut self, device: DeviceId, key: Key, out: &mut Output) {
        if self.find_held(device, key).is_some() {
            return; // a second press with no release between
        }
        let since = self.now();
        let dev = match self.device_index(device) {
            Some(dev) if self.screen_focus => dev,
            _ => {
                self.put(key, KeyValue::Press, Source::Passthrough, out);
                self.hold(device, key, since, HeldAs::key(Some(key)));
                return;
            }
        };
        self.last_device = Some(device);
        let changed = self.resolve_holds_for_press(out);
        let mut mapped = key;
        if let Some(m) = self.modmap_for(dev, key) {
            let config = Arc::clone(&self.config);
            let target = match config.modmaps()[m].kind() {
                ModmapKind::Plain(map) => map[&key],
                ModmapKind::Multipurpose(map) => {
                    // Undecided itself, so nothing else ends the repeat.
                    if changed {
                        self.modifiers_changed(true, out);
                    }
                    let what = HeldAs::Pending {
                        mp: map[&key],
                        modmap: m,
                    };
                    self.hold(device, key, since, what);
                    return;
                }
            };
            self.record(Decision::Modmap {
                modmap: m,
                key,
                target,
            });
            match target {
                ModTarget::Key(k) => mapped = k,
                ModTarget::Role(r) => {
                    let role = Assignment::for_role(r, self.settings.multi_lang);
                    self.hold_role(device, key, since, role, out);
                    return;
                }
                ModTarget::Raw(k) => {
                    self.raw_down(device, key, k, since, out);
                    return;
                }
            }
        }
        self.after_modmap(dev, key, mapped, since, out);
    }

    /// Holds physical `key` as `role`, suspended.
    pub(crate) fn hold_role(
        &mut self,
        device: DeviceId,
        key: Key,
        since: Instant,
        role: Assignment,
        out: &mut Output,
    ) {
        self.hold(device, key, since, HeldAs::role(role));
        self.role_held(device, key, out);
    }

    /// Role key `key` has just been held: a held chord sees a modifier
    /// change, and the role is resumed at once if its suspend timeout is
    /// zero or the pointer was active within the recency window.
    pub(crate) fn role_held(&mut self, device: DeviceId, key: Key, out: &mut Output) {
        self.modifiers_changed(true, out);
        self.resume_if_instant(device, key, out);
    }

    /// Holds physical key `physical` as raw modifier `key`, which goes
    /// down at once.
    pub(crate) fn raw_down(
        &mut self,
        device: DeviceId,
        physical: Key,
        key: Key,
        since: Instant,
        out: &mut Output,
    ) {
        self.put(key, KeyValue::Press, Source::Passthrough, out);
        self.hold(device, physical, since, HeldAs::Raw { key });
        self.modifiers_changed(true, out);
    }

    /// Roles, then keymaps, for `key` (physical key `physical` after
    /// modmaps) on device number `dev`.
    pub(crate) fn after_modmap(
        &mut self,
        dev: usize,
        physical: Key,
        key: Key,
        since: Instant,
        out: &mut Output,
    ) {
        let device = self.devices[dev].id;
        let kbtype = self.devices[dev].kbtype;
        if let Some(role) = role_of(kbtype, self.context, self.settings.multi_lang, key) {
            self.hold_role(device, physical, since, role, out);
        } else if is_modifier(key) {
            self.raw_down(device, physical, key, since, out);
        } else {
            self.key_down(dev, physical, key, since, out);
        }
    }

    /// A non-modifier key goes down: the keymap lookup decides.
    pub(crate) fn key_down(
        &mut self,
        dev: usize,
        physical: Key,
        key: Key,
        since: Instant,
        out: &mut Output,
    ) {
        let device = self.devices[dev].id;
        // Only the last key pressed repeats, so a held chord ends here and
        // no other key is repeating any more.
        self.end_chord(out);
        for h in &mut self.held {
            match &mut h.what {
                HeldAs::Role { used, .. } => *used = true,
                HeldAs::Key { repeating, .. } => *repeating = false,
                _ => {}
            }
        }
        let mut found = self.lookup(dev, key);
        if let Some(t) = self.tapping {
            let same = matches!(found, Found::Entry { keymap, combo }
                if t.device == device && keymap == t.keymap && combo == t.combo);
            if same {
                self.hold(device, physical, since, HeldAs::key(None));
                // A tap sooner than min_tap_delay after the last one does
                // not count.
                if since >= t.last + self.timeouts_for(device).min_tap_delay {
                    self.tap_again(since, out);
                }
                return;
            }
            self.resolve_tapping(out);
            found = self.lookup(dev, key);
        }
        self.set_this_press.fill(false);
        if found != Found::Defaults {
            self.diagnostics_at = None;
        }
        let what = match found {
            Found::Entry { keymap, combo } => {
                self.record(Decision::Keymap { keymap, combo });
                let config = Arc::clone(&self.config);
                let action = config.keymaps()[keymap]
                    .get(&combo)
                    .expect("lookup found this entry");
                if let Action::Multitap(_) = action {
                    self.tapping = Some(Tapping {
                        device,
                        keymap,
                        combo,
                        key,
                        count: 1,
                        last: since,
                    });
                    self.hold(device, physical, since, HeldAs::key(None));
                    return;
                }
                if let Some(chord) = self.single_chord(action) {
                    self.hold_chord(action, chord, key, out)
                } else {
                    let passed = self.run(action, key, out);
                    if !passed {
                        self.settle(Source::Synthetic, out);
                    }
                    HeldAs::key(passed.then_some(key))
                }
            }
            Found::Defaults if self.diagnostics_tap(device, key, since, out) => HeldAs::key(None),
            Found::Defaults => {
                let combo = Mask::of(&self.held).describe(key);
                self.record(Decision::Defaults { combo });
                self.defaults(key, out);
                HeldAs::key(Some(key))
            }
        };
        self.end_press();
        self.hold(device, physical, since, what);
    }

    /// One-shot state (`reset = "next_key"`): every such variable the key
    /// press in progress did not set goes back to its default.
    pub(crate) fn end_press(&mut self) {
        let config = Arc::clone(&self.config);
        for (id, decl) in config.states().iter() {
            if decl.reset() == Some(cabbie_config::Reset::NextKey)
                && !self.set_this_press[id.index()]
            {
                let default: &StateValue = decl.default();
                if &self.state[id.index()] != default {
                    self.state[id.index()] = default.clone();
                }
            }
        }
    }
}
