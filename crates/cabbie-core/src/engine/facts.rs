//! What the engine is told about the world: focus, environment,
//! features, settings, state, LEDs and screen focus. Each change that can
//! alter which keymaps apply rebuilds the per-device caches.

use std::sync::Arc;

use cabbie_config::{
    Context, Feature, Features, Focus, Setting, SettingValue, Settings, StateId, StateValue,
    settings::SettingError,
};

use super::{Engine, StateError};
use crate::env::Environment;
use crate::output::Output;
use crate::roles::resolve_kbtype;

impl Engine {
    /// Sets the focused window (`SetFocus`). When the app changes (its
    /// wm_class or app_id) every output key is released (keys.md, Output):
    /// held keys stay held but drive nothing until pressed again, held
    /// roles come back down through the role defaults or pointer activity,
    /// and a pending multitap or bind is dropped. A title change alone
    /// releases nothing. State variables with `reset = "app_change"` go
    /// back to their defaults when the wm_class changes.
    pub fn set_focus(&mut self, focus: Focus, out: &mut Output) {
        if focus.wm_class != self.focus.wm_class || focus.app_id != self.focus.app_id {
            self.lift_all(out);
        }
        if focus.wm_class != self.focus.wm_class {
            let config = Arc::clone(&self.config);
            for (id, decl) in config.states().iter() {
                if decl.reset() == Some(cabbie_config::Reset::AppChange) {
                    self.state[id.index()] = decl.default().clone();
                }
            }
        }
        self.focus = focus;
        self.refocus();
    }

    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    /// The focused app's context.
    pub fn context(&self) -> Context {
        self.context
    }

    /// Sets the desktop, distro and desktop version `when` tests.
    pub fn set_environment(&mut self, env: Environment) {
        self.env = env;
        self.rebuild_all();
    }

    /// The desktop, distro and desktop version `when` tests.
    pub fn environment(&self) -> &Environment {
        &self.env
    }

    pub fn set_feature(&mut self, feature: Feature, on: bool) {
        self.features.set(feature, on);
        self.rebuild_all();
    }

    pub fn features(&self) -> Features {
        self.features
    }

    /// Sets a setting at runtime. Device keyboard types are resolved again,
    /// since `kbtype_override` and `pc_layout` feed them.
    pub fn set_setting(
        &mut self,
        setting: Setting,
        value: SettingValue,
    ) -> Result<(), SettingError> {
        self.settings.set(setting, value)?;
        for d in &mut self.devices {
            d.kbtype = resolve_kbtype(&self.settings, d.info.detected);
        }
        self.rebuild_all();
        Ok(())
    }

    /// Replaces every feature flag and setting at once (a reload layering
    /// the runtime toggles over the new config). Device keyboard types are
    /// resolved again, as for [`Engine::set_setting`].
    pub fn set_toggles(&mut self, features: Features, settings: Settings) {
        self.features = features;
        self.settings = settings;
        for d in &mut self.devices {
            d.kbtype = resolve_kbtype(&self.settings, d.info.detected);
        }
        self.rebuild_all();
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Sets a state variable directly (tests and `cabbie test --state`).
    pub fn set_state(&mut self, id: StateId, value: StateValue) -> Result<(), StateError> {
        let slot = self
            .state
            .get_mut(id.index())
            .ok_or(StateError::Unknown(id))?;
        if slot.kind() != value.kind() {
            return Err(StateError::WrongKind(id));
        }
        *slot = value;
        Ok(())
    }

    /// Every state variable's value, indexed by [`StateId::index`].
    pub fn state(&self) -> &[StateValue] {
        &self.state
    }

    /// Sets the NumLock and CapsLock LED state `when` tests, both known.
    pub fn set_locks(&mut self, numlock: bool, capslock: bool) {
        self.set_lock_state(Some(numlock), Some(capslock));
    }

    /// Sets the NumLock and CapsLock LED state `when` tests; `None` is a
    /// lock the daemon does not know (no keyboard with its LED). A `when`
    /// part naming an unknown lock holds for neither value. Both start
    /// unknown.
    pub fn set_lock_state(&mut self, numlock: Option<bool>, capslock: Option<bool>) {
        self.numlock = numlock;
        self.capslock = capslock;
    }

    /// The lock state `when` tests (numlock, capslock).
    pub fn locks(&self) -> (Option<bool>, Option<bool>) {
        (self.numlock, self.capslock)
    }

    /// Sets screen focus (keys.md, Screen focus). While it is off, every
    /// key passes through untouched. A transition either way releases
    /// everything first ([`Engine::release_all`]).
    pub fn set_screen_focus(&mut self, on: bool, out: &mut Output) {
        if on != self.screen_focus {
            self.release_all(out);
        }
        self.screen_focus = on;
    }

    pub fn screen_focus(&self) -> bool {
        self.screen_focus
    }
}
