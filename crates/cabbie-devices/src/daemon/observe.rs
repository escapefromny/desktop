//! What the rest of cabbie learns from the daemon, and what it changes in
//! it besides keys: the [`Observer`] told whenever something `Status()`
//! reports may have changed, a config [`Reload`], and a runtime setting.

use std::fmt;
use std::sync::Arc;

use cabbie_config::{Config, Features, Setting, SettingValue, Settings};
use cabbie_core::DeviceInfo;

use crate::classify::{Class, classify, keypad_excluded};
use crate::daemon::{Daemon, DeviceState, Record, Remapper};
use crate::kbtype;

/// Told, on the main thread, after anything that may change what the
/// daemon reports: a control request, a device appearing, leaving or
/// failing, a device retried, the daemon's own effects, a key from a
/// keyboard other than the last one, and before engine effects run (so
/// diagnostics read the state they were asked about). Never per key on
/// one keyboard. It must not block: it runs between key events.
pub trait Observer<R> {
    fn observe(&mut self, engine: &mut R, records: &[Record], enabled: bool);
}

/// A config that loaded, with the runtime toggles already layered over
/// its features and settings.
pub struct Reload {
    pub config: Arc<Config>,
    pub features: Features,
    pub settings: Settings,
}

impl fmt::Debug for Reload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reload")
            .field("features", &self.features)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

impl<R: Remapper> Daemon<R> {
    /// Sets the observer, replacing any before it.
    pub fn set_observer(&mut self, observer: Box<dyn Observer<R>>) {
        self.observer = Some(observer);
    }

    pub(super) fn observe(&mut self) {
        if let Some(o) = self.observer.as_mut() {
            o.observe(&mut self.engine, &self.records, self.enabled);
        }
    }

    /// Swaps in a reloaded config (keys.md, Lifecycle): the engine takes
    /// it from the next key, and the device rules are applied again to
    /// every device, closing what is newly excluded and opening what is
    /// newly included.
    pub fn reload(&mut self, reload: Reload) {
        let Reload {
            config,
            features,
            settings,
        } = reload;
        self.rules = config.devices().clone();
        self.settings = settings;
        self.engine.set_config(config, features, settings);
        for i in 0..self.records.len() {
            self.reapply(i);
        }
        log::info!("config reloaded");
    }

    /// A runtime setting (`SetSetting`, `toggle_forced_numpad`). Keyboard
    /// types are resolved again, since `kbtype_override` and `pc_layout`
    /// feed them. A value the setting cannot take changes nothing.
    pub fn set_setting(&mut self, setting: Setting, value: SettingValue) {
        if let Err(e) = self.engine.set_setting(setting, value) {
            log::warn!("{e}");
            return;
        }
        // The engine took it, so the same value is valid here.
        let _ = self.settings.set(setting, value);
        for r in &mut self.records {
            if r.kbtype.is_some() {
                r.kbtype = Some(kbtype::resolve(&r.facts, &self.rules, &self.settings));
            }
        }
    }

    /// Classifies record `i` again under the current rules and settings.
    /// A device whose handling changed is closed and opened anew; one
    /// whose type or keypad exclusion changed is told to the engine again.
    /// Returns whether the device was closed and opened anew.
    pub(super) fn reapply(&mut self, i: usize) -> bool {
        let r = &self.records[i];
        let classified = classify(&r.facts, &self.rules, &self.mode);
        let kbtype = (classified.class == Class::Keyboard)
            .then(|| kbtype::resolve(&r.facts, &self.rules, &self.settings));
        let keypad = keypad_excluded(&r.facts, &self.rules);
        if classified.handling == r.classified.handling {
            let retype = kbtype != r.kbtype || keypad != r.keypad_excluded;
            let r = &mut self.records[i];
            (r.classified, r.kbtype, r.keypad_excluded) = (classified, kbtype, keypad);
            if retype && r.state == DeviceState::Grabbed {
                let info = DeviceInfo {
                    name: r.facts.name.clone(),
                    detected: kbtype::detect(&r.facts, &self.rules).0,
                    keypad_excluded: keypad,
                };
                self.engine.add_device(r.id, info);
            }
            return false;
        }
        self.close(i);
        let r = &mut self.records[i];
        log::info!(
            "{} ({}) is now {}: {}",
            r.facts.name,
            r.event,
            classified.class.name(),
            classified.reason
        );
        (r.classified, r.kbtype, r.keypad_excluded) = (classified, kbtype, keypad);
        r.state = DeviceState::Left;
        // Not starting: a permission problem waits and retries.
        let _ = self.open(i);
        true
    }
}
