//! What `Status()` reports (dbus-contract.md, `Status()` keys): the engine's
//! part, which a [`Control`](crate::Control) supplies, plus the version and
//! the config error, which the service adds. No field carries key data.
//!
//! The same structure is what diagnostics print (keys.md, Lifecycle):
//! `cabbie context` decodes it from the running daemon with
//! [`Status::from_dict`], and the double-tap notification
//! ([`Notification::diagnostics`](crate::notifications::Notification::diagnostics)),
//! `type_context` and `log_context` all show its [`Report`].

mod report;
pub(crate) mod wire;

pub use report::Report;
pub use wire::{DecodeError, Dict};

use cabbie_config::{Context, Features, Focus, KbType, Settings};

/// The cabbie version this crate was built as.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How cabbie classified an input device (keys.md, Devices).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DeviceClass {
    Keyboard,
    Pointer,
    Virtual,
    Ignored,
}

impl DeviceClass {
    /// Every class, in declaration order.
    pub const ALL: &'static [DeviceClass] = &[
        DeviceClass::Keyboard,
        DeviceClass::Pointer,
        DeviceClass::Virtual,
        DeviceClass::Ignored,
    ];

    /// The name `Status()` uses.
    pub const fn name(self) -> &'static str {
        match self {
            DeviceClass::Keyboard => "keyboard",
            DeviceClass::Pointer => "pointer",
            DeviceClass::Virtual => "virtual",
            DeviceClass::Ignored => "ignored",
        }
    }

    /// The class with exactly this name.
    pub fn from_name(name: &str) -> Option<DeviceClass> {
        Self::ALL.iter().copied().find(|c| c.name() == name)
    }
}

/// One input device, as `Status()` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceStatus {
    pub name: String,
    pub class: DeviceClass,
    /// The keyboard type, or `None` for a device that is not a keyboard.
    pub kbtype: Option<KbType>,
    pub grabbed: bool,
    /// The synthetic device ID (keys.md, Devices).
    pub id: String,
}

/// The engine's part of the status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineStatus {
    /// Whether remapping is enabled.
    pub enabled: bool,
    /// Whether this screen has input focus (KVM).
    pub screen_focus: bool,
    pub context: Context,
    /// The focus tuple as last pushed.
    pub focus: Focus,
    /// Names of the groups the focused app matches.
    pub groups: Vec<String>,
    /// Names of the keymaps whose `when` matches now, in order.
    pub active_keymaps: Vec<String>,
    pub devices: Vec<DeviceStatus>,
    /// Every feature flag's current value.
    pub features: Features,
    /// Every setting's current value.
    pub settings: Settings,
    /// The desktop `when` tests (`gnome`, `kde`, ...); empty when unknown.
    pub desktop: String,
    /// The distro `when` tests (`ubuntu`, `fedora`, ...); empty when
    /// unknown.
    pub distro: String,
    /// The desktop's major version, when known.
    pub desktop_version: Option<u32>,
    /// A counter that moves on whenever what keys do may have changed for
    /// every app at once: a config reload (good or failed), enabling or
    /// disabling, a feature, setting or screen-focus change, the current
    /// keyboard's type, and the desktop detected at startup. Typing never
    /// moves it. Clients cache what they derive from the keymaps (the
    /// `DisplayChords` answers) until it changes; only a change means
    /// anything, not the value. 0 from a daemon that does not report it
    /// (0.1.1 and before) or has not yet reported its first state.
    pub keymap_generation: u64,
}

impl Default for EngineStatus {
    /// A daemon with no focus source and no devices: enabled, screen focus
    /// on, `gui` with an empty app, the default features and settings, and
    /// an unknown environment.
    fn default() -> Self {
        EngineStatus {
            enabled: true,
            screen_focus: true,
            context: Context::Gui,
            focus: Focus::default(),
            groups: Vec::new(),
            active_keymaps: Vec::new(),
            devices: Vec::new(),
            features: Features::defaults(),
            settings: Settings::default(),
            desktop: String::new(),
            distro: String::new(),
            desktop_version: None,
            keymap_generation: 0,
        }
    }
}

/// Everything `Status()` reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// The daemon's version.
    pub version: String,
    /// `file:line:col: reason` of the error that kept the last good config,
    /// or `None` when the config is good.
    pub config_error: Option<String>,
    pub engine: EngineStatus,
}

impl Status {
    /// The status of this build of the daemon.
    pub fn new(engine: EngineStatus, config_error: Option<String>) -> Status {
        Status {
            version: VERSION.to_owned(),
            config_error,
            engine,
        }
    }

    /// Whether `self` and `other` report the same thing, apart from the
    /// focused window's title. `StatusChanged` is not sent for a title-only
    /// change, to avoid a signal on every title update.
    pub fn same_but_title(&self, other: &Status) -> bool {
        let untitled = |s: &Status| {
            let mut s = s.clone();
            s.engine.focus.title.clear();
            s
        };
        untitled(self) == untitled(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cabbie_config::Feature;

    #[test]
    fn device_class_names() {
        let names: Vec<_> = DeviceClass::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names, ["keyboard", "pointer", "virtual", "ignored"]);
        assert_eq!(
            DeviceClass::from_name("pointer"),
            Some(DeviceClass::Pointer)
        );
        assert_eq!(DeviceClass::from_name("Pointer"), None);
    }

    #[test]
    fn default_engine_status_is_a_daemon_without_focus_or_devices() {
        let s = EngineStatus::default();
        assert!(s.enabled && s.screen_focus);
        assert_eq!(s.context, Context::Gui);
        assert_eq!(s.focus, Focus::default());
        assert!(s.groups.is_empty() && s.active_keymaps.is_empty() && s.devices.is_empty());
        assert_eq!(s.features, Features::defaults());
        assert_eq!((s.desktop.as_str(), s.distro.as_str()), ("", ""));
        assert_eq!(s.desktop_version, None);
        assert_eq!(s.keymap_generation, 0);
    }

    #[test]
    fn new_status_carries_this_version() {
        let s = Status::new(EngineStatus::default(), None);
        assert_eq!(s.version, env!("CARGO_PKG_VERSION"));
        assert!(!s.version.is_empty());
    }

    #[test]
    fn title_only_changes_are_the_same_status() {
        let a = Status::new(EngineStatus::default(), None);
        let mut b = a.clone();
        b.engine.focus.title = "Inbox".into();
        assert!(a.same_but_title(&b) && b.same_but_title(&a));
        b.engine.focus.wm_class = "thunderbird".into();
        assert!(!a.same_but_title(&b));
    }

    #[test]
    fn every_other_change_is_a_different_status() {
        let a = Status::new(EngineStatus::default(), None);
        let changes: Vec<fn(&mut Status)> = vec![
            |s| s.version.push('x'),
            |s| s.config_error = Some("x".into()),
            |s| s.engine.enabled = false,
            |s| s.engine.screen_focus = false,
            |s| s.engine.context = Context::Terminal,
            |s| s.engine.focus.app_id = "a".into(),
            |s| s.engine.groups.push("terminals".into()),
            |s| s.engine.active_keymaps.push("k".into()),
            |s| s.engine.features.set(Feature::UserA, false),
            |s| s.engine.settings.multi_lang = true,
            |s| s.engine.desktop = "gnome".into(),
            |s| s.engine.distro = "ubuntu".into(),
            |s| s.engine.desktop_version = Some(49),
            |s| s.engine.keymap_generation += 1,
            |s| {
                s.engine.devices.push(DeviceStatus {
                    name: "kbd".into(),
                    class: DeviceClass::Keyboard,
                    kbtype: Some(KbType::Apple),
                    grabbed: true,
                    id: "1".into(),
                })
            },
        ];
        for (i, change) in changes.into_iter().enumerate() {
            let mut b = a.clone();
            change(&mut b);
            assert!(!a.same_but_title(&b), "change {i}");
        }
    }
}
