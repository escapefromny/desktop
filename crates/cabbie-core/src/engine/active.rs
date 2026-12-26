//! The keymaps and modmaps that apply to a device, cached per change.
//!
//! A `when` clause splits in two. The focus-dependent parts (app, title,
//! device, kbtype, context, desktop, distro, desktop_version, feature,
//! setting) can only change when the engine is told something changed,
//! so they are evaluated once per change, per device, and the result is
//! cached as a list. The per-key parts (numlock, capslock, state) are
//! cheap comparisons, tested on each lookup against the cached list. The
//! timeout overrides are split the same way: the cache lists the ones
//! whose focus-dependent parts hold, and the per-key parts are tested each
//! time a timeout is used.
//!
//! The lists are rebuilt for every device as part of each change (and for
//! a device when it is added), never later, so nothing can read a list
//! built for another config or context: a key decided after a change (a
//! pending tap or hold, or a repeating key evaluated again) uses the
//! lists for the config and context in effect when it is decided.

use std::sync::Arc;

use cabbie_config::{Condition, InputCombo, Key};

use super::Engine;
use super::held::Mask;

/// What a keymap lookup found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// Keymap number `keymap` has `combo`.
    Entry { keymap: usize, combo: InputCombo },
    /// No keymap has an entry: the role defaults apply.
    Defaults,
}

impl Engine {
    /// The focus-dependent parts of `cond`, for device number `dev`.
    fn static_match(&self, cond: &Condition, dev: usize) -> bool {
        self.evaluations.set(self.evaluations.get() + 1);
        let d = &self.devices[dev];
        cond.matches_focus(&self.focus)
            && cond.matches_device(&d.info.name)
            && cond.kbtype().is_none_or(|s| s.contains(d.kbtype))
            && cond.context().is_none_or(|s| s.contains(self.context))
            && cond.matches_environment(
                &self.env.desktop,
                &self.env.distro,
                self.env.desktop_version,
            )
            && cond.feature().is_none_or(|f| self.features.contains(f))
            && cond
                .setting()
                .iter()
                .all(|(s, allowed)| allowed.contains(&self.settings.get(*s)))
    }

    /// The per-key parts of `cond`.
    pub(crate) fn dynamic_match(&self, cond: &Condition) -> bool {
        // An unknown lock satisfies neither value (R-R1-B-6).
        cond.numlock().is_none_or(|on| self.numlock == Some(on))
            && cond.capslock().is_none_or(|on| self.capslock == Some(on))
            && cond.matches_state(&self.state)
    }

    /// Rebuilds every device's lists (something they depend on changed).
    pub(crate) fn rebuild_all(&mut self) {
        for dev in 0..self.devices.len() {
            self.rebuild(dev);
        }
    }

    /// Rebuilds device number `dev`'s lists, reusing their allocations.
    pub(crate) fn rebuild(&mut self, dev: usize) {
        let config = Arc::clone(&self.config);
        let mut keymaps = std::mem::take(&mut self.devices[dev].keymaps);
        let mut modmaps = std::mem::take(&mut self.devices[dev].modmaps);
        let mut overrides = std::mem::take(&mut self.devices[dev].timeout_overrides);
        keymaps.clear();
        modmaps.clear();
        overrides.clear();
        for (i, k) in config.keymaps().iter().enumerate() {
            if !k.is_empty() && self.static_match(k.when(), dev) {
                keymaps.push(i);
            }
        }
        for (i, m) in config.modmaps().iter().enumerate() {
            if self.static_match(m.when(), dev) {
                modmaps.push(i);
            }
        }
        for (i, o) in config.timeouts().overrides().iter().enumerate() {
            if self.static_match(o.when(), dev) {
                overrides.push(i);
            }
        }
        let d = &mut self.devices[dev];
        d.keymaps = keymaps;
        d.modmaps = modmaps;
        d.timeout_overrides = overrides;
    }

    /// The first applicable modmap that maps `key` on device `dev`. A
    /// keypad-excluded device's keypad keys have none.
    pub(crate) fn modmap_for(&self, dev: usize, key: Key) -> Option<usize> {
        let d = &self.devices[dev];
        if d.info.keypad_excluded && is_keypad(key) {
            return None;
        }
        let modmaps = self.config.modmaps();
        d.modmaps
            .iter()
            .copied()
            .find(|&i| modmaps[i].maps(key) && self.dynamic_match(modmaps[i].when()))
    }

    /// The first applicable keymap with an entry for `key` and the held
    /// keys on device `dev`.
    pub(crate) fn lookup(&self, dev: usize, key: Key) -> Found {
        let mut candidates = [InputCombo::bare(key); 16];
        let n = Mask::of(&self.held).candidates(key, &mut candidates);
        let keymaps = self.config.keymaps();
        for &i in &self.devices[dev].keymaps {
            let k = &keymaps[i];
            if !self.dynamic_match(k.when()) {
                continue;
            }
            if let Some(&combo) = candidates[..n].iter().find(|c| k.get(c).is_some()) {
                return Found::Entry { keymap: i, combo };
            }
        }
        Found::Defaults
    }
}

/// Whether `key` is on the keypad: every `KP*` key (KP0–KP9, KPENTER,
/// KPDOT, KPPLUS, …). NUMLOCK is not one.
fn is_keypad(key: Key) -> bool {
    key.name().starts_with("KP")
}
