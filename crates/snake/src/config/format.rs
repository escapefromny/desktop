use indexmap::IndexMap;
use serde::Deserialize;

use crate::model::MenuItem;

/// A single entry in a custom menu config file.
/// Either a menu item with label + action (accel/url/exec), or a separator "---".
#[derive(Deserialize, Debug, Clone)]
#[serde(untagged)]
pub(crate) enum ConfigEntry {
    Item {
        label: String,
        #[serde(default)]
        accel: String,
        #[serde(default)]
        url: String,
        #[serde(default)]
        exec: String,
    },
    Separator(String),
}

/// Parsed custom menu config: menu name → entries (insertion-ordered).
pub(crate) type MenuConfig = IndexMap<String, Vec<ConfigEntry>>;

/// Top-level wrapper for a custom menu config file.
/// The "defaults" key holds the standard menu set; future sibling keys can add
/// per-WM-class overrides without restructuring the file.
#[derive(Deserialize, Debug)]
#[cfg(test)]
pub(crate) struct AppConfig {
    pub(crate) defaults: MenuConfig,
}

/// Convert a parsed config into a Vec<MenuItem> (one submenu per top-level key).
/// Preserves the order menus appear in the JSON file.
pub(crate) fn config_to_menuitems(config: MenuConfig) -> Vec<MenuItem> {
    config
        .into_iter()
        .map(|(menu_name, entries)| {
            let children = entries
                .into_iter()
                .filter_map(|entry| match entry {
                    ConfigEntry::Separator(ref s) if s == "---" => Some(MenuItem {
                        fallback_keys: String::new(),
                        accel_display: String::new(),
                        id: String::new(),
                        label: String::new(),
                        item_type: "separator".into(),
                        enabled: false,
                        action: String::new(),
                        submenu_id: String::new(),
                        children: vec![],
                        accel: String::new(),
                        url: String::new(),
                        exec: String::new(),
                        toggle_type: String::new(),
                        toggle_state: None,
                        builtin: String::new(),
                    }),
                    ConfigEntry::Item { label, accel, url, exec } => Some(MenuItem {
                        fallback_keys: String::new(),
                        accel_display: String::new(),
                        id: String::new(),
                        label,
                        item_type: "item".into(),
                        enabled: true,
                        action: String::new(),
                        submenu_id: String::new(),
                        children: vec![],
                        accel,
                        url,
                        exec,
                        toggle_type: String::new(),
                        toggle_state: None,
                        builtin: String::new(),
                    }),
                    // Non-"---" strings are silently ignored
                    ConfigEntry::Separator(_) => None,
                })
                .collect();

            MenuItem {
                fallback_keys: String::new(),
                accel_display: String::new(),
                id: String::new(),
                label: menu_name,
                item_type: "submenu".into(),
                enabled: true,
                action: String::new(),
                submenu_id: String::new(),
                children,
                accel: String::new(),
                url: String::new(),
                exec: String::new(),
                toggle_type: String::new(),
                toggle_state: None,
                builtin: String::new(),
            }
        })
        .collect()
}
