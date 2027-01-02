//! Typed GSettings model, GVariant serialization, and live `gsettings` store/monitor.

pub mod gvariant;
mod monitor;
mod parser;
mod store;

use std::collections::BTreeMap;

pub use monitor::Monitor;
pub use store::Store;

/// GSettings schema ID for the EscapeFromNY GNOME Shell extension.
pub const SCHEMA_ID: &str = "org.gnome.shell.extensions.escapefromny";

/// Built-in menu bar status icons that can be hidden via `menubar-hidden-icons`.
pub const BUILTIN_MENUBAR_ICONS: &[(&str, &str)] = &[
    ("battery", "Battery"),
    ("volume", "Sound"),
    ("wifi", "Wi-Fi & Network"),
    ("bluetooth", "Bluetooth"),
    ("tray", "System Tray"),
];

/// GSettings key names for `org.gnome.shell.extensions.escapefromny`.
pub mod keys {
    pub const MENUBAR_ENABLED: &str = "menubar-enabled";
    pub const DOCK_ENABLED: &str = "dock-enabled";
    pub const KEYBOARD_ENABLED: &str = "keyboard-enabled";
    pub const WINDOW_BUTTONS_ENABLED: &str = "window-buttons-enabled";
    pub const KEYS_ENABLED: &str = "keys-enabled";

    pub const MENUBAR_OPACITY: &str = "menubar-opacity";
    pub const MENUBAR_LOGO: &str = "menubar-logo";
    pub const MENUBAR_HIDDEN_ICONS: &str = "menubar-hidden-icons";

    pub const DOCK_ICON_SIZE: &str = "dock-icon-size";
    pub const DOCK_MAGNIFICATION: &str = "dock-magnification";
    pub const DOCK_OPACITY: &str = "dock-opacity";
    pub const DOCK_GRID_OPACITY: &str = "dock-grid-opacity";
    pub const DOCK_SHOW_INDICATORS: &str = "dock-show-indicators";
    pub const DOCK_ANIMATE_OPENING: &str = "dock-animate-opening";
    pub const DOCK_SHOW_RECENT: &str = "dock-show-recent";
    pub const DOCK_SHOW_APPS_BUTTON: &str = "dock-show-apps-button";
    pub const DOCK_STACKS_SHOW_APPLICATIONS: &str = "dock-stacks-show-applications";
    pub const DOCK_STACKS_APPLICATIONS_ORDER: &str = "dock-stacks-applications-order";
    pub const DOCK_STACKS_APPLICATIONS_DISPLAY: &str = "dock-stacks-applications-display";
    pub const DOCK_STACKS_APPLICATIONS_VIEW: &str = "dock-stacks-applications-view";
    pub const DOCK_STACKS: &str = "dock-stacks";

    pub const TOGGLE_MAC_KEYS: &str = "toggle-mac-keys";
    pub const QUIT_APP: &str = "quit-app";
    pub const HIDE_APP: &str = "hide-app";
    pub const HIDE_OTHERS: &str = "hide-others";
    pub const KEY_MISSION_CONTROL: &str = "key-mission-control";
    pub const KEY_LAUNCHPAD: &str = "key-launchpad";
}

/// One configured folder stack entry in `dock-stacks` (`aa{ss}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderStack {
    pub path: String,
    pub sort: String,
    pub order: String,
    pub display: String,
    pub view: String,
    /// Unknown dictionary keys preserved across read/write round-trips.
    pub extra: BTreeMap<String, String>,
}

impl FolderStack {
    /// Schema default Downloads folder stack.
    pub fn downloads_default() -> Self {
        Self {
            path: "xdg:download".to_owned(),
            sort: "date-created".to_owned(),
            order: "descending".to_owned(),
            display: "stack".to_owned(),
            view: "fan".to_owned(),
            extra: BTreeMap::new(),
        }
    }

    /// Creates a new folder stack with schema-defined defaults for `path`.
    pub fn new_folder(path: impl Into<String>) -> Self {
        let path = path.into();
        if path == "xdg:download" {
            return Self::downloads_default();
        }
        Self {
            path,
            sort: "name".to_owned(),
            order: "ascending".to_owned(),
            display: "folder".to_owned(),
            view: "grid".to_owned(),
            extra: BTreeMap::new(),
        }
    }

    /// Builds a [`FolderStack`] from a parsed GVariant dictionary, preserving extra keys.
    pub fn from_dict(mut dict: BTreeMap<String, String>) -> Option<Self> {
        let path = dict.remove("path")?;
        if path.is_empty() {
            return None;
        }
        let defaults = Self::new_folder(path.clone());
        let sort = dict.remove("sort").unwrap_or(defaults.sort);
        let order = dict.remove("order").unwrap_or(defaults.order);
        let display = dict.remove("display").unwrap_or(defaults.display);
        let view = dict.remove("view").unwrap_or(defaults.view);
        Some(Self {
            path,
            sort,
            order,
            display,
            view,
            extra: dict,
        })
    }

    /// Converts back to a GVariant string dictionary, keeping any extra keys intact.
    pub fn to_dict(&self) -> BTreeMap<String, String> {
        let mut dict = self.extra.clone();
        dict.insert("path".to_owned(), self.path.clone());
        dict.insert("sort".to_owned(), self.sort.clone());
        dict.insert("order".to_owned(), self.order.clone());
        dict.insert("display".to_owned(), self.display.clone());
        dict.insert("view".to_owned(), self.view.clone());
        dict
    }
}

/// Complete typed snapshot of all user-facing EscapeFromNY desktop settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopSettings {
    // General
    pub menubar_enabled: bool,
    pub dock_enabled: bool,
    pub keyboard_enabled: bool,
    pub window_buttons_enabled: bool,
    pub keys_enabled: bool,

    // Menu Bar
    pub menubar_opacity: i32,
    pub menubar_hidden_icons: Vec<String>,
    /// The path of a picture, or empty for the skull.
    pub menubar_logo: String,

    // Dock
    pub dock_icon_size: i32,
    pub dock_magnification: i32,
    pub dock_opacity: i32,
    pub dock_grid_opacity: i32,
    pub dock_show_indicators: bool,
    pub dock_animate_opening: bool,
    pub dock_show_recent: bool,
    pub dock_show_apps_button: bool,
    pub dock_stacks_show_applications: bool,
    pub dock_stacks_applications_order: String,
    pub dock_stacks_applications_display: String,
    pub dock_stacks_applications_view: String,
    pub dock_stacks: Vec<FolderStack>,

    // Keyboard & Shortcuts
    pub toggle_mac_keys: Vec<String>,
    pub quit_app: Vec<String>,
    pub hide_app: Vec<String>,
    pub hide_others: Vec<String>,
    pub key_mission_control: Vec<String>,
    pub key_launchpad: Vec<String>,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            menubar_enabled: true,
            dock_enabled: true,
            keyboard_enabled: false,
            window_buttons_enabled: true,
            keys_enabled: true,

            menubar_opacity: 100,
            menubar_hidden_icons: Vec::new(),
            menubar_logo: String::new(),

            dock_icon_size: 48,
            dock_magnification: 88,
            dock_opacity: 80,
            dock_grid_opacity: 82,
            dock_show_indicators: true,
            dock_animate_opening: true,
            dock_show_recent: true,
            dock_show_apps_button: true,
            dock_stacks_show_applications: true,
            dock_stacks_applications_order: "ascending".to_owned(),
            dock_stacks_applications_display: "folder".to_owned(),
            dock_stacks_applications_view: "grid".to_owned(),
            dock_stacks: vec![FolderStack::downloads_default()],

            toggle_mac_keys: Vec::new(),
            quit_app: vec!["<Control><Alt><Super>q".to_owned()],
            hide_app: vec!["<Control><Alt><Super>h".to_owned()],
            hide_others: vec!["<Control><Shift><Alt><Super>h".to_owned()],
            key_mission_control: vec!["XF86LaunchA".to_owned()],
            key_launchpad: vec!["XF86LaunchB".to_owned()],
        }
    }
}

impl DesktopSettings {
    /// Returns whether built-in menu bar status icon `id` is currently hidden.
    pub fn is_icon_hidden(&self, id: &str) -> bool {
        self.menubar_hidden_icons
            .iter()
            .any(|item| item.eq_ignore_ascii_case(id))
    }

    /// Returns an updated `menubar_hidden_icons` list with `id` hidden or shown.
    pub fn with_icon_hidden(&self, id: &str, hidden: bool) -> Vec<String> {
        let mut next: Vec<String> = self
            .menubar_hidden_icons
            .iter()
            .filter(|item| !item.eq_ignore_ascii_case(id))
            .cloned()
            .collect();
        if hidden {
            next.push(id.to_owned());
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_stack_preserves_extra_fields() {
        let mut dict = BTreeMap::new();
        dict.insert("path".to_owned(), "/home/bob/Work".to_owned());
        dict.insert("future-flag".to_owned(), "enabled".to_owned());
        let stack = FolderStack::from_dict(dict).unwrap();
        assert_eq!(stack.sort, "name");
        assert_eq!(stack.view, "grid");
        assert_eq!(stack.extra.get("future-flag").unwrap(), "enabled");

        let back = stack.to_dict();
        assert_eq!(back.get("path").unwrap(), "/home/bob/Work");
        assert_eq!(back.get("future-flag").unwrap(), "enabled");
    }

    #[test]
    fn hidden_icon_toggles_cleanly() {
        let mut settings = DesktopSettings::default();
        assert!(!settings.is_icon_hidden("bluetooth"));
        settings.menubar_hidden_icons = settings.with_icon_hidden("bluetooth", true);
        assert!(settings.is_icon_hidden("bluetooth"));
        settings.menubar_hidden_icons = settings.with_icon_hidden("bluetooth", true);
        assert_eq!(settings.menubar_hidden_icons, vec!["bluetooth"]);
        settings.menubar_hidden_icons = settings.with_icon_hidden("bluetooth", false);
        assert!(settings.menubar_hidden_icons.is_empty());
    }
}
