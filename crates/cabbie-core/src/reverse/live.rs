//! [`Live`]: what the reverse lookup copies from the running engine.

use std::fmt;
use std::sync::Arc;

use cabbie_config::{Config, Features, Settings, StateValue};

use crate::DeviceInfo;
use crate::env::Environment;

/// Everything the lookup needs from the live engine, copied so that the
/// search runs elsewhere (on the D-Bus method's thread) while the engine
/// keeps handling keys. [`crate::Engine::reverse_live`] takes it; the
/// fields are public so tests and the daemon can adjust it.
#[derive(Clone)]
pub struct Live {
    /// Remapping is on (`SetEnabled`). The daemon owns this switch; with
    /// it off every answer is empty.
    pub enabled: bool,
    /// This screen has input focus. With it off keys pass through
    /// untouched (keys.md, Screen focus), which counts as disabled.
    pub screen_focus: bool,
    pub config: Arc<Config>,
    pub features: Features,
    pub settings: Settings,
    /// Every state variable's value, indexed by `StateId::index`.
    pub state: Vec<StateValue>,
    /// The focused window's wm_class. Asked about another app, the
    /// variables with `reset = "app_change"` read as their defaults, as
    /// they will once that app has the focus.
    pub focus_wm_class: String,
    pub env: Environment,
    pub numlock: Option<bool>,
    pub capslock: Option<bool>,
    /// Whether IBus is running, so `unicode` actions can type.
    pub ibus: bool,
    /// The keyboard `Status()` treats as current (the one the last key
    /// came from, else the first grabbed). `None` with no keyboard: the
    /// lookup then assumes a PC keyboard nothing identifies, whose type
    /// `pc_layout` decides (Apple under the default `label`).
    pub keyboard: Option<DeviceInfo>,
}

impl Live {
    /// A fresh engine's view of `config`: enabled, screen focus on, the
    /// config's features, settings and state defaults, no focus, no
    /// desktop, unknown locks, IBus running and no keyboard.
    pub fn new(config: Arc<Config>) -> Live {
        Live {
            enabled: true,
            screen_focus: true,
            features: config.features(),
            settings: *config.settings(),
            state: config.states().defaults(),
            focus_wm_class: String::new(),
            env: Environment::default(),
            numlock: None,
            capslock: None,
            ibus: true,
            keyboard: None,
            config,
        }
    }
}

impl fmt::Debug for Live {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Live")
            .field("enabled", &self.enabled)
            .field("screen_focus", &self.screen_focus)
            .field("features", &self.features)
            .field("settings", &self.settings)
            .field("state", &self.state)
            .field("focus_wm_class", &self.focus_wm_class)
            .field("env", &self.env)
            .field("keyboard", &self.keyboard)
            .finish_non_exhaustive()
    }
}
