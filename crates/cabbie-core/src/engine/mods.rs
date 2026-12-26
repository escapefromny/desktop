//! The output's modifier keys: what rests down between emissions, and
//! bringing the output to exactly a set.
//!
//! The modifier keys are brought to exactly what each emission needs,
//! released first, then pressed. Their resting set is, while a chord is
//! held for a held key (keys.md, Key repeat), exactly that chord's
//! modifiers; otherwise the default outputs of the held roles that have
//! been resumed (gone out through the role defaults at least once), the
//! raw keys held, the modifiers a `bind` holds (keys.md, Bound output) and
//! any modifier key passed through untouched. A key that goes out through
//! the role defaults brings them to rest; an action only settles them,
//! releasing what is not resting and pressing only what a bind holds. So
//! a remapped combo
//! never leaks a suspended input modifier, and a role lifted for a remap
//! and then released never reads as a lone tap.

use cabbie_config::{Key, Mods};

use super::Engine;
use super::held::HeldAs;
use crate::output::{KeyValue, Output, Source};
use crate::roles::{Assignment, Base, MODIFIER_KEYS, mod_key};

/// A set of the eight modifier keys, as bits in [`MODIFIER_KEYS`] order.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct ModKeys(u8);

impl ModKeys {
    pub(crate) const EMPTY: ModKeys = ModKeys(0);

    fn bit(key: Key) -> u8 {
        MODIFIER_KEYS
            .iter()
            .position(|&k| k == key)
            .map_or(0, |i| 1 << i)
    }

    /// The set plus `key`; a non-modifier key adds nothing.
    pub(crate) fn with(self, key: Key) -> Self {
        ModKeys(self.0 | Self::bit(key))
    }

    pub(crate) fn of(mods: Mods) -> Self {
        mods.iter().fold(ModKeys(0), |s, m| s.with(mod_key(m)))
    }

    pub(crate) fn contains(self, key: Key) -> bool {
        self.0 & Self::bit(key) != 0
    }

    pub(crate) fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl Engine {
    /// The modifiers of the chord held for a held key, if one is.
    fn chord_mods(&self) -> Option<ModKeys> {
        self.held.iter().find_map(|h| match h.what {
            HeldAs::Chord { mods, .. } => Some(mods),
            _ => None,
        })
    }

    /// The modifier keys that rest down between emissions.
    pub(crate) fn resting(&self) -> ModKeys {
        if let Some(mods) = self.chord_mods() {
            return mods;
        }
        self.held.iter().fold(self.bound, |set, h| match h.what {
            HeldAs::Role {
                role,
                resumed: true,
                ..
            } => role
                .default_output(self.context)
                .map_or(set, |k| set.with(k)),
            HeldAs::Raw { key } | HeldAs::Key { out: Some(key), .. } => set.with(key),
            _ => set,
        })
    }

    /// Writes one key event and tracks it.
    pub(crate) fn put(&mut self, key: Key, value: KeyValue, source: Source, out: &mut Output) {
        self.pressed.set(key, value != KeyValue::Release);
        out.key(key, value, source);
    }

    /// Releases output key `key` if it is down.
    pub(crate) fn lift(&mut self, key: Key, source: Source, out: &mut Output) {
        if self.pressed.is_down(key) {
            self.put(key, KeyValue::Release, source, out);
        }
    }

    /// Brings the output's modifier keys to exactly `target`.
    pub(crate) fn set_mods(&mut self, target: ModKeys, source: Source, out: &mut Output) {
        for key in MODIFIER_KEYS {
            if self.pressed.is_down(key) && !target.contains(key) {
                self.put(key, KeyValue::Release, source, out);
            }
        }
        for key in MODIFIER_KEYS {
            if !self.pressed.is_down(key) && target.contains(key) {
                self.put(key, KeyValue::Press, source, out);
            }
        }
    }

    /// Brings the modifiers to their resting set, pressing as needed.
    pub(crate) fn rest(&mut self, source: Source, out: &mut Output) {
        let resting = self.resting();
        self.set_mods(resting, source, out);
    }

    /// Releases every output modifier that is not resting, and presses
    /// only what a `bind` holds (unless a chord is held).
    pub(crate) fn settle(&mut self, source: Source, out: &mut Output) {
        let resting = self.resting();
        let bound = if self.chord_mods().is_some() {
            ModKeys::EMPTY
        } else {
            self.bound
        };
        for key in MODIFIER_KEYS {
            if self.pressed.is_down(key) && !resting.contains(key) {
                self.put(key, KeyValue::Release, source, out);
            }
        }
        for key in MODIFIER_KEYS {
            if !self.pressed.is_down(key) && bound.contains(key) {
                self.put(key, KeyValue::Press, source, out);
            }
        }
    }

    /// A `bind` fired with output modifiers `mods`: they stay down for as
    /// long as any role held now, other than Shift, stays held (keys.md,
    /// Bound output: releasing Cmd picks the app, while Shift only steps
    /// backwards). With only Shift roles held, they hold it. With no role
    /// held it is a plain chord. The holders are exactly the ones this
    /// rule names now: a Shift that held an earlier Shift-only bind lets
    /// go of it once another role binds.
    pub(crate) fn bind(&mut self, mods: ModKeys) {
        let not_shift = |role: &Assignment| role.base != Base::Shift;
        let only_shift = !self
            .held
            .iter()
            .any(|h| matches!(&h.what, HeldAs::Role { role, .. } if not_shift(role)));
        let mut any = false;
        for h in &mut self.held {
            if let HeldAs::Role { role, binds, .. } = &mut h.what {
                *binds = only_shift || not_shift(role);
                any |= *binds;
            }
        }
        if any {
            self.bound = mods;
        }
    }

    /// Ends the bind once no role that holds it is held. Returns whether
    /// it ended.
    pub(crate) fn unbind_if_released(&mut self) -> bool {
        let holding = self
            .held
            .iter()
            .any(|h| matches!(h.what, HeldAs::Role { binds: true, .. }));
        if holding || self.bound.is_empty() {
            return false;
        }
        self.bound = ModKeys::EMPTY;
        true
    }
}
