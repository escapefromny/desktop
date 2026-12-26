//! The engine side of the service: what the D-Bus object calls into.

use cabbie_config::settings::SettingError;
use cabbie_config::{Feature, Focus, Setting, SettingValue};

use crate::status::EngineStatus;

/// The engine operations behind `com.escapefromny.cabbie1`.
///
/// The service validates every call before it gets here: names are already
/// known features and settings, and a setting's value already has the
/// right kind. It also owns persistence (`runtime.toml`), the
/// `StatusChanged` signal and the config error, so an implementation only
/// applies the change and reports the current state.
///
/// Calls arrive on zbus's executor thread, one at a time, and should
/// return promptly: an implementation typically forwards the change to the
/// engine thread over a channel and keeps a snapshot for
/// [`Control::status`]. Changes that start inside the daemon (hotplug, the
/// KVM watcher, a config reload) are announced with
/// [`ServiceHandle::refresh`](crate::ServiceHandle::refresh).
pub trait Control: Send + Sync + 'static {
    /// The focused window changed (`SetFocus`).
    fn set_focus(&mut self, focus: Focus);

    /// Screen focus changed (`SetScreenFocus`); the most recent write wins.
    fn set_screen_focus(&mut self, has_focus: bool);

    /// Remapping was turned on or off (`SetEnabled`).
    fn set_enabled(&mut self, enabled: bool);

    /// A feature flag was toggled (`SetFeature`).
    fn set_feature(&mut self, feature: Feature, on: bool);

    /// A setting was changed (`SetSetting`). `value` has the setting's
    /// kind; an error (a choice the setting does not have) is returned to
    /// the caller as `InvalidValue`, and nothing is persisted.
    fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError>;

    /// The engine's current state, for `Status()`.
    fn status(&self) -> EngineStatus;

    /// `DisplayChords`: for each GTK accelerator in `accels`, the physical
    /// chord (in `cabbie test` notation) that cabbie turns into exactly
    /// it while an app with `app_id` and `wm_class` has focus, under the
    /// live config, switches, features, settings and keyboard; `""` when
    /// none does, the accelerator cannot be read, or remapping is off.
    /// One answer per accelerator, in order. Reads only: nothing changes
    /// and nothing is announced (see `cabbie_core::reverse`).
    fn display_chords(&self, app_id: &str, wm_class: &str, accels: &[String]) -> Vec<String>;
}
