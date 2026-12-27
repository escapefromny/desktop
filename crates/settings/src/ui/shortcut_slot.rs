//! Metadata and GSettings field accessors for the 6 configurable shortcut bindings.

use crate::gsettings::{DesktopSettings, keys};

/// All six configurable shortcut bindings in `org.gnome.shell.extensions.escapefromny`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutSlot {
    ToggleMacKeys,
    QuitApp,
    HideApp,
    HideOthers,
    MissionControl,
    Launchpad,
}

impl ShortcutSlot {
    pub const ALL: [Self; 6] = [
        Self::ToggleMacKeys,
        Self::QuitApp,
        Self::HideApp,
        Self::HideOthers,
        Self::MissionControl,
        Self::Launchpad,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::ToggleMacKeys => keys::TOGGLE_MAC_KEYS,
            Self::QuitApp => keys::QUIT_APP,
            Self::HideApp => keys::HIDE_APP,
            Self::HideOthers => keys::HIDE_OTHERS,
            Self::MissionControl => keys::KEY_MISSION_CONTROL,
            Self::Launchpad => keys::KEY_LAUNCHPAD,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleMacKeys => "Toggle Mac Keys",
            Self::QuitApp => "Quit Focused App",
            Self::HideApp => "Hide Focused App",
            Self::HideOthers => "Hide Other Apps",
            Self::MissionControl => "Mission Control",
            Self::Launchpad => "Launchpad",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::ToggleMacKeys => "Toggle cabbie Mac key remapping on or off",
            Self::QuitApp => "Ask the focused app to quit (Cmd-Q)",
            Self::HideApp => "Minimize all windows of the focused app (Cmd-H)",
            Self::HideOthers => "Minimize windows of all other apps (Option-Cmd-H)",
            Self::MissionControl => "Open or close the Activities overview",
            Self::Launchpad => "Open or close the application grid",
        }
    }

    pub fn get(self, settings: &DesktopSettings) -> &[String] {
        match self {
            Self::ToggleMacKeys => &settings.toggle_mac_keys,
            Self::QuitApp => &settings.quit_app,
            Self::HideApp => &settings.hide_app,
            Self::HideOthers => &settings.hide_others,
            Self::MissionControl => &settings.key_mission_control,
            Self::Launchpad => &settings.key_launchpad,
        }
    }

    pub fn set(self, settings: &mut DesktopSettings, values: Vec<String>) {
        match self {
            Self::ToggleMacKeys => settings.toggle_mac_keys = values,
            Self::QuitApp => settings.quit_app = values,
            Self::HideApp => settings.hide_app = values,
            Self::HideOthers => settings.hide_others = values,
            Self::MissionControl => settings.key_mission_control = values,
            Self::Launchpad => settings.key_launchpad = values,
        }
    }
}
