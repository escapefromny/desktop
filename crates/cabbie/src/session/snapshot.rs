//! What the daemon last reported: the engine's part of `Status()`, the
//! keyboard diagnostics are about, and the notification switches of the
//! config in use. The daemon's observer writes it; the D-Bus methods and
//! the effects handler read it.
//!
//! It also keeps `keymap_generation` (C1-f): a counter that moves when
//! what a chord turns into may have changed, so a client that cached
//! `DisplayChords` answers knows to ask again. The observer carries it
//! from one snapshot to the next and adds one when the [`Fingerprint`]
//! differs; a failed reload adds one through [`Snapshot::bump`].

use std::sync::{Arc, Mutex};

use cabbie_config::{Config, Features, Focus, KbType, Notifications, Settings};
use cabbie_core::context::{matched_groups, resolve_context};
use cabbie_core::env::Environment;
use cabbie_core::{DeviceId, Engine};
use cabbie_dbus::{DeviceClass, DeviceStatus, EngineStatus};
use cabbie_devices::Class;
use cabbie_devices::daemon::{DeviceState, EngineRemapper, Record};
use cabbie_devices::rules::synthetic_id_with_phys;

/// Shared between the observer, the service and the effects handler.
pub type Shared = Arc<Mutex<Snapshot>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub engine: EngineStatus,
    /// The keyboard the report is about: the one the last key came from,
    /// else the first grabbed keyboard.
    pub device: Option<DeviceStatus>,
    /// The daemon's id for that keyboard, for `DisplayChords`.
    pub current: Option<DeviceId>,
    pub notifications: Notifications,
    /// What the mappings depend on, as of this snapshot; `None` before
    /// the daemon's first observation.
    pub fingerprint: Option<Fingerprint>,
}

/// Everything that decides what a physical chord turns into, other than
/// the focus a `DisplayChords` caller names: the config in use (by
/// identity, so every reload counts even when nothing in it changed),
/// the enable switch, the features and settings, the type of the current
/// keyboard and screen focus. The desktop environment is detected once,
/// before the first observation, which always counts (see
/// [`Snapshot::carry`]), and stays the same for the daemon's life.
#[derive(Clone, Debug)]
pub struct Fingerprint {
    pub config: Arc<Config>,
    pub enabled: bool,
    pub screen_focus: bool,
    pub features: Features,
    pub settings: Settings,
    pub kbtype: Option<KbType>,
}

impl PartialEq for Fingerprint {
    fn eq(&self, other: &Fingerprint) -> bool {
        // Holding the Arc keeps the old config alive, so a new one can
        // never reuse its address.
        Arc::ptr_eq(&self.config, &other.config)
            && self.enabled == other.enabled
            && self.screen_focus == other.screen_focus
            && self.features == other.features
            && self.settings == other.settings
            && self.kbtype == other.kbtype
    }
}

impl Eq for Fingerprint {}

impl Snapshot {
    /// Before the daemon has started: no devices and no focus, and the
    /// environment the engine will be given.
    pub fn initial(
        config: &Config,
        features: Features,
        settings: Settings,
        environment: &Environment,
    ) -> Snapshot {
        let focus = Focus::default();
        Snapshot {
            engine: EngineStatus {
                context: resolve_context(config, &focus),
                groups: matched_groups(config, &focus),
                features,
                settings,
                ..environment_status(environment)
            },
            device: None,
            current: None,
            notifications: config.notifications(),
            fingerprint: None,
        }
    }

    /// Takes `keymap_generation` over from `prev`, one higher when the
    /// fingerprint changed. The first observation always counts, since
    /// the initial snapshot has none: that is the daemon's start with the
    /// detected desktop environment.
    pub fn carry(&mut self, prev: &Snapshot) {
        let changed = self.fingerprint != prev.fingerprint;
        self.engine.keymap_generation = prev.engine.keymap_generation + u64::from(changed);
    }

    /// One more `keymap_generation`, for a change the fingerprint cannot
    /// see: a reload that failed.
    pub fn bump(&mut self) {
        self.engine.keymap_generation += 1;
    }

    /// The engine status, with screen focus as the shared state has it
    /// (the engine applies it a moment later).
    pub fn read(&self, screen_focus: bool) -> EngineStatus {
        EngineStatus {
            screen_focus,
            ..self.engine.clone()
        }
    }

    /// The state of `engine` and `records` now.
    pub fn take(
        engine: &mut EngineRemapper,
        records: &[Record],
        enabled: bool,
        screen_focus: bool,
    ) -> Snapshot {
        let devices: Vec<DeviceStatus> = records.iter().map(device_status).collect();
        let grabbed = |id| {
            records
                .iter()
                .position(|r| r.id == id && r.state == DeviceState::Grabbed)
        };
        let engine = engine.engine_mut();
        let current = engine
            .last_device()
            .and_then(grabbed)
            .or_else(|| records.iter().position(|r| r.state == DeviceState::Grabbed));
        let report = engine.report_for(current.map(|i| records[i].id));
        let environment = environment_status(engine.environment());
        let fingerprint = Fingerprint {
            config: engine.config().clone(),
            enabled,
            screen_focus,
            features: engine.features(),
            settings: *engine.settings(),
            kbtype: current.and_then(|i| devices[i].kbtype),
        };
        Snapshot {
            engine: EngineStatus {
                enabled,
                screen_focus,
                context: report.context,
                focus: engine.focus().clone(),
                groups: report.groups,
                active_keymaps: report.keymaps,
                devices: devices.clone(),
                features: engine.features(),
                settings: *engine.settings(),
                ..environment
            },
            device: current.map(|i| devices[i].clone()),
            current: current.map(|i| records[i].id),
            notifications: config_notifications(engine),
            fingerprint: Some(fingerprint),
        }
    }
}

/// The default status with `env`'s desktop, distro and desktop version.
fn environment_status(env: &Environment) -> EngineStatus {
    EngineStatus {
        desktop: env.desktop.clone(),
        distro: env.distro.clone(),
        desktop_version: env.desktop_version,
        ..EngineStatus::default()
    }
}

fn config_notifications(engine: &Engine) -> Notifications {
    engine.config().notifications()
}

fn device_status(r: &Record) -> DeviceStatus {
    DeviceStatus {
        name: r.facts.name.clone(),
        class: match r.classified.class {
            Class::Keyboard => DeviceClass::Keyboard,
            Class::Pointer => DeviceClass::Pointer,
            Class::Virtual => DeviceClass::Virtual,
            Class::Ignored => DeviceClass::Ignored,
        },
        kbtype: r.kbtype.as_ref().map(|(k, _)| *k),
        grabbed: r.state == DeviceState::Grabbed,
        id: synthetic_id_with_phys(&r.facts),
    }
}
