use tempfile::TempDir;

use super::write_config;
use crate::config::format::{config_to_menuitems, MenuConfig};
use crate::config::resolve_config;

// --- config_to_menuitems ---

#[test]
fn converts_single_menu_with_items() {
    let config: MenuConfig = serde_json::from_str(
        r#"{
            "File": [
                { "label": "New", "accel": "<Primary>n" },
                { "label": "Open", "accel": "<Primary>o" }
            ]
        }"#,
    )
    .unwrap();

    let items = config_to_menuitems(config);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].label, "File");
    assert_eq!(items[0].item_type, "submenu");
    assert!(items[0].enabled);
    assert_eq!(items[0].children.len(), 2);
    assert_eq!(items[0].children[0].label, "New");
    assert_eq!(items[0].children[0].accel, "<Primary>n");
    assert_eq!(items[0].children[0].item_type, "item");
    assert_eq!(items[0].children[1].label, "Open");
    assert_eq!(items[0].children[1].accel, "<Primary>o");
}

#[test]
fn converts_separators() {
    let config: MenuConfig = serde_json::from_str(
        r#"{
            "File": [
                { "label": "New", "accel": "<Primary>n" },
                "---",
                { "label": "Quit", "accel": "<Primary>q" }
            ]
        }"#,
    )
    .unwrap();

    let items = config_to_menuitems(config);
    let children = &items[0].children;
    assert_eq!(children.len(), 3);
    assert_eq!(children[0].label, "New");
    assert_eq!(children[1].item_type, "separator");
    assert_eq!(children[1].label, "");
    assert!(!children[1].enabled);
    assert_eq!(children[2].label, "Quit");
}

#[test]
fn ignores_invalid_separator_strings() {
    let config: MenuConfig = serde_json::from_str(
        r#"{
            "File": [
                { "label": "New", "accel": "<Primary>n" },
                "not-a-separator",
                "====",
                { "label": "Quit", "accel": "<Primary>q" }
            ]
        }"#,
    )
    .unwrap();

    let items = config_to_menuitems(config);
    assert_eq!(items[0].children.len(), 2);
}

#[test]
fn multiple_menus_preserve_insertion_order() {
    let config: MenuConfig = serde_json::from_str(
        r#"{
            "View": [{ "label": "Zoom In", "accel": "<Primary>plus" }],
            "Edit": [{ "label": "Undo", "accel": "<Primary>z" }],
            "File": [{ "label": "New", "accel": "<Primary>n" }]
        }"#,
    )
    .unwrap();

    let items = config_to_menuitems(config);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].label, "View");
    assert_eq!(items[1].label, "Edit");
    assert_eq!(items[2].label, "File");
}

#[test]
fn items_enabled_with_no_action() {
    let config: MenuConfig = serde_json::from_str(
        r#"{ "File": [{ "label": "New", "accel": "<Primary>n" }] }"#,
    )
    .unwrap();

    let items = config_to_menuitems(config);
    let item = &items[0].children[0];
    assert!(item.enabled);
    assert!(item.action.is_empty());
    assert!(item.submenu_id.is_empty());
    assert!(item.toggle_type.is_empty());
    assert!(item.toggle_state.is_none());
}

#[test]
fn empty_accel_preserved() {
    let config: MenuConfig =
        serde_json::from_str(r#"{ "Help": [{ "label": "About", "accel": "" }] }"#).unwrap();

    let items = config_to_menuitems(config);
    assert_eq!(items[0].children[0].label, "About");
    assert_eq!(items[0].children[0].accel, "");
}

#[test]
fn empty_entries_array() {
    let config: MenuConfig =
        serde_json::from_str(r#"{ "Empty": [] }"#).unwrap();

    let items = config_to_menuitems(config);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].label, "Empty");
    assert_eq!(items[0].children.len(), 0);
}

// --- url and exec support ---

#[test]
fn item_with_url_only() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "google-chrome.json",
        r#"{ "defaults": { "Help": [{ "label": "Help Center", "url": "https://support.google.com/chrome" }] } }"#,
    );

    let items = resolve_config("google-chrome", None, dir.path()).unwrap();
    let item = &items[0].children[0];
    assert_eq!(item.label, "Help Center");
    assert_eq!(item.url, "https://support.google.com/chrome");
    assert!(item.accel.is_empty());
    assert!(item.exec.is_empty());
}

#[test]
fn item_with_exec_only() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "google-chrome.json",
        r#"{ "defaults": { "Tools": [{ "label": "Task Manager", "exec": "google-chrome chrome://task-manager" }] } }"#,
    );

    let items = resolve_config("google-chrome", None, dir.path()).unwrap();
    let item = &items[0].children[0];
    assert_eq!(item.label, "Task Manager");
    assert_eq!(item.exec, "google-chrome chrome://task-manager");
    assert!(item.accel.is_empty());
    assert!(item.url.is_empty());
}

#[test]
fn item_with_label_only() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "app.json",
        r#"{ "defaults": { "Help": [{ "label": "About" }] } }"#,
    );

    let items = resolve_config("app", None, dir.path()).unwrap();
    let item = &items[0].children[0];
    assert_eq!(item.label, "About");
    assert!(item.accel.is_empty());
    assert!(item.url.is_empty());
    assert!(item.exec.is_empty());
}

#[test]
fn mixed_accel_url_exec_items() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "google-chrome.json",
        r#"{
            "defaults": {
                "File": [
                    { "label": "New Tab", "accel": "<Primary>t" },
                    { "label": "Settings", "url": "chrome://settings" },
                    "---",
                    { "label": "Clear Cache", "exec": "rm -rf ~/.cache/chrome" }
                ]
            }
        }"#,
    );

    let items = resolve_config("google-chrome", None, dir.path()).unwrap();
    let children = &items[0].children;
    assert_eq!(children.len(), 4);

    assert_eq!(children[0].label, "New Tab");
    assert_eq!(children[0].accel, "<Primary>t");
    assert!(children[0].url.is_empty());

    assert_eq!(children[1].label, "Settings");
    assert_eq!(children[1].url, "chrome://settings");
    assert!(children[1].accel.is_empty());

    assert_eq!(children[2].item_type, "separator");

    assert_eq!(children[3].label, "Clear Cache");
    assert_eq!(children[3].exec, "rm -rf ~/.cache/chrome");
    assert!(children[3].accel.is_empty());
}
