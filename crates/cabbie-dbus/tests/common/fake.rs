//! A [`Control`] that records every call and keeps an [`EngineStatus`] the
//! test can also change behind the service's back.

use std::sync::{Arc, Mutex};

use cabbie_config::settings::SettingError;
use cabbie_config::{Feature, Focus, Setting, SettingValue};
use cabbie_dbus::{Control, EngineStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Focus(Focus),
    ScreenFocus(bool),
    Enabled(bool),
    Feature(Feature, bool),
    Setting(Setting, SettingValue),
    DisplayChords(String, String, Vec<String>),
}

#[derive(Clone, Debug, Default)]
pub struct FakeControl {
    pub status: Arc<Mutex<EngineStatus>>,
    pub calls: Arc<Mutex<Vec<Call>>>,
    /// When set, `set_setting` refuses every value, as an engine might.
    pub refuse_settings: Arc<Mutex<bool>>,
    /// What `display_chords` returns, as it is, whatever it was asked.
    pub chords: Arc<Mutex<Vec<String>>>,
}

impl FakeControl {
    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub fn edit(&self, f: impl FnOnce(&mut EngineStatus)) {
        f(&mut self.status.lock().unwrap());
    }

    fn record(&self, call: Call) {
        self.calls.lock().unwrap().push(call);
    }
}

impl Control for FakeControl {
    fn set_focus(&mut self, focus: Focus) {
        self.record(Call::Focus(focus.clone()));
        self.edit(|s| s.focus = focus);
    }

    fn set_screen_focus(&mut self, has_focus: bool) {
        self.record(Call::ScreenFocus(has_focus));
        self.edit(|s| s.screen_focus = has_focus);
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.record(Call::Enabled(enabled));
        self.edit(|s| s.enabled = enabled);
    }

    fn set_feature(&mut self, feature: Feature, on: bool) {
        self.record(Call::Feature(feature, on));
        self.edit(|s| s.features.set(feature, on));
    }

    fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError> {
        if *self.refuse_settings.lock().unwrap() {
            return Err(SettingError { setting, value });
        }
        self.record(Call::Setting(setting, value));
        let mut status = self.status.lock().unwrap();
        status.settings.set(setting, value)
    }

    fn status(&self) -> EngineStatus {
        self.status.lock().unwrap().clone()
    }

    fn display_chords(&self, app_id: &str, wm_class: &str, accels: &[String]) -> Vec<String> {
        self.record(Call::DisplayChords(
            app_id.into(),
            wm_class.into(),
            accels.to_vec(),
        ));
        self.chords.lock().unwrap().clone()
    }
}
