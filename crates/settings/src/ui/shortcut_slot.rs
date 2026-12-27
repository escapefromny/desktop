//! Metadata and GSettings field accessors for user-configurable shortcut bindings.
//!
//! Internal `cabbie` -> `snake-bridge` handoff chords (`quit-app`, `hide-app`,
//! `hide-others`) are intentionally excluded so users do not break remapped
//! Cmd-Q / Cmd-H behavior.

use crate::gsettings::{DesktopSettings, keys};

/// User-facing shortcut bindings in `org.gnome.shell.extensions.escapefromny`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutSlot {
    ToggleMacKeys,
    MissionControl,
    Launchpad,
}

impl ShortcutSlot {
    pub const ALL: [Self; 3] = [Self::ToggleMacKeys, Self::MissionControl, Self::Launchpad];

    pub fn key(self) -> &'static str {
        match self {
            Self::ToggleMacKeys => keys::TOGGLE_MAC_KEYS,
            Self::MissionControl => keys::KEY_MISSION_CONTROL,
            Self::Launchpad => keys::KEY_LAUNCHPAD,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleMacKeys => "Toggle Mac Keys",
            Self::MissionControl => "Mission Control",
            Self::Launchpad => "Launchpad",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::ToggleMacKeys => "Toggle cabbie Mac key remapping on or off",
            Self::MissionControl => "Open or close the Activities overview",
            Self::Launchpad => "Open or close the application grid",
        }
    }

    pub fn get(self, settings: &DesktopSettings) -> &[String] {
        match self {
            Self::ToggleMacKeys => &settings.toggle_mac_keys,
            Self::MissionControl => &settings.key_mission_control,
            Self::Launchpad => &settings.key_launchpad,
        }
    }

    pub fn set(self, settings: &mut DesktopSettings, values: Vec<String>) {
        match self {
            Self::ToggleMacKeys => settings.toggle_mac_keys = values,
            Self::MissionControl => settings.key_mission_control = values,
            Self::Launchpad => settings.key_launchpad = values,
        }
    }
}
