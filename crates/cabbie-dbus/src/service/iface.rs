//! The `com.escapefromny.cabbie1` object.

use std::sync::{Arc, Mutex};

use cabbie_config::{Feature, Focus, Setting, SettingValue};
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Value;

use crate::control::Control;
use crate::error::MethodError;
use crate::runtime::{RuntimeStore, StoreError};
use crate::status::Status;
use crate::status::wire::Dict;

use super::Log;

/// The exported object: the engine's [`Control`], the runtime store the
/// toggles persist to, the config error, and the last status seen, which
/// decides whether a change is worth a `StatusChanged`.
pub(crate) struct Cabbie<C> {
    control: C,
    runtime: Arc<Mutex<RuntimeStore>>,
    config_error: Option<String>,
    last: Status,
    log: Log,
}

impl<C: Control> Cabbie<C> {
    pub(crate) fn new(control: C, runtime: Arc<Mutex<RuntimeStore>>, log: Log) -> Self {
        let last = Status::new(control.status(), None);
        Cabbie {
            control,
            runtime,
            config_error: None,
            last,
            log,
        }
    }

    pub(crate) fn control(&mut self) -> &mut C {
        &mut self.control
    }

    pub(crate) fn current(&self) -> Status {
        Status::new(self.control.status(), self.config_error.clone())
    }

    pub(crate) fn set_config_error(&mut self, error: Option<String>) {
        self.config_error = error;
    }

    /// Takes a fresh status and returns whether it differs from the last
    /// one in more than the focus title.
    pub(crate) fn changed(&mut self) -> bool {
        let now = self.current();
        let changed = !now.same_but_title(&self.last);
        self.last = now;
        changed
    }

    /// Runs the persistence step, logging a failure: the toggle already
    /// applies, so the call still succeeds.
    fn persist(&self, save: impl FnOnce(&mut RuntimeStore) -> Result<(), StoreError>) {
        let mut store = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = save(&mut store) {
            (self.log)(&format!("{}: {e}", store.path().display()));
        }
    }

    async fn announce(&mut self, emitter: &SignalEmitter<'_>) {
        if self.changed()
            && let Err(e) = Self::status_changed(emitter).await
        {
            (self.log)(&format!("cannot send StatusChanged: {e}"));
        }
    }
}

/// A `SetSetting` value as the setting's kind: `s` for an enum or
/// `kbtype_override`, `b` for a bool.
fn setting_value(setting: Setting, value: &Value<'_>) -> Result<SettingValue, MethodError> {
    let invalid = |what: String| MethodError::InvalidValue(what);
    match (setting.choices(), value) {
        (None, Value::Bool(b)) => Ok(SettingValue::Bool(*b)),
        (Some(choices), Value::Str(s)) => setting.choice(s).ok_or_else(|| {
            invalid(format!(
                "`{s}` is not a value of `{setting}`; expected one of: {}",
                choices.join(", ")
            ))
        }),
        (None, v) => Err(invalid(format!(
            "`{setting}` takes a boolean (b), not `{}`",
            v.value_signature()
        ))),
        (Some(_), v) => Err(invalid(format!(
            "`{setting}` takes a string (s), not `{}`",
            v.value_signature()
        ))),
    }
}

#[interface(name = "com.escapefromny.cabbie1")]
impl<C: Control> Cabbie<C> {
    async fn set_focus(
        &mut self,
        app_id: String,
        wm_class: String,
        title: String,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        self.control.set_focus(Focus {
            app_id,
            wm_class,
            title,
        });
        self.announce(&emitter).await;
    }

    async fn set_screen_focus(
        &mut self,
        has_focus: bool,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        self.control.set_screen_focus(has_focus);
        self.announce(&emitter).await;
    }

    async fn set_enabled(
        &mut self,
        enabled: bool,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        self.control.set_enabled(enabled);
        self.announce(&emitter).await;
    }

    async fn set_feature(
        &mut self,
        name: String,
        on: bool,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), MethodError> {
        let feature = Feature::from_name(&name)
            .ok_or_else(|| MethodError::UnknownFeature(format!("no feature named `{name}`")))?;
        self.control.set_feature(feature, on);
        self.persist(|store| Ok(store.set_feature(feature, on)?));
        self.announce(&emitter).await;
        Ok(())
    }

    async fn set_setting(
        &mut self,
        name: String,
        value: Value<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), MethodError> {
        let setting = Setting::from_name(&name)
            .ok_or_else(|| MethodError::UnknownSetting(format!("no setting named `{name}`")))?;
        let value = setting_value(setting, &value)?;
        self.control
            .set_setting(setting, value)
            .map_err(|e| MethodError::InvalidValue(e.to_string()))?;
        self.persist(|store| store.set_setting(setting, value));
        self.announce(&emitter).await;
        Ok(())
    }

    fn status(&self) -> Dict {
        self.current().to_dict()
    }

    /// Configuration-derived, not key events (keys.md: "No key events
    /// cross this interface"): which chord makes each accelerator. Exactly
    /// one answer per accelerator whatever the control returns; changes
    /// nothing, so it sends no `StatusChanged`.
    fn display_chords(&self, app_id: String, wm_class: String, accels: Vec<String>) -> Vec<String> {
        let mut chords = self.control.display_chords(&app_id, &wm_class, &accels);
        chords.resize(accels.len(), String::new());
        chords
    }

    #[zbus(signal)]
    pub(crate) async fn status_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}
