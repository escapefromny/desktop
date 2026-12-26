use std::path::Path;

use tempfile::TempDir;

use super::write_config;
use crate::config::resolve_config;

// --- resolve_config ---

#[test]
fn resolve_by_full_app_id() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "Google-Chrome.json",
        r#"{ "defaults": { "File": [{ "label": "New Tab", "accel": "<Primary>t" }] } }"#,
    );

    let items = resolve_config("Google-Chrome", None, dir.path()).unwrap();
    assert_eq!(items[0].label, "File");
    assert_eq!(items[0].children[0].label, "New Tab");
}

#[test]
fn resolve_by_last_segment() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "Warp.json",
        r#"{ "defaults": { "File": [{ "label": "New Window", "accel": "<Primary>n" }] } }"#,
    );

    let items = resolve_config("dev.warp.Warp", None, dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "New Window");
}

#[test]
fn resolve_by_display_name() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "chrome.json",
        r#"{ "defaults": { "File": [{ "label": "New Tab", "accel": "<Primary>t" }] } }"#,
    );

    let items = resolve_config("Google-Chrome", Some("Chrome"), dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "New Tab");
}

#[test]
fn resolve_by_lowercase_display_name() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "Chrome.json",
        r#"{ "defaults": { "File": [{ "label": "New Tab", "accel": "<Primary>t" }] } }"#,
    );

    let items = resolve_config("Google-Chrome", Some("Chrome"), dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "New Tab");
}

#[test]
fn resolve_priority_full_id_first() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "Google-Chrome.json",
        r#"{ "defaults": { "File": [{ "label": "From Full ID", "accel": "" }] } }"#,
    );
    write_config(
        dir.path(),
        "chrome.json",
        r#"{ "defaults": { "File": [{ "label": "From Display Name", "accel": "" }] } }"#,
    );

    let items = resolve_config("Google-Chrome", Some("Chrome"), dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "From Full ID");
}

#[test]
fn resolve_no_match() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "firefox.json",
        r#"{ "defaults": { "File": [{ "label": "New", "accel": "<Primary>n" }] } }"#,
    );
    assert!(resolve_config("dev.warp.Warp", Some("Warp"), dir.path()).is_none());
}

#[test]
fn resolve_excludes_names_json() {
    let dir = TempDir::new().unwrap();
    // names.json has a different schema; even if app_id resolves to "names",
    // it must not be treated as a menu config.
    write_config(
        dir.path(),
        "names.json",
        r#"{ "google-chrome": "Chrome" }"#,
    );
    assert!(resolve_config("names", None, dir.path()).is_none());
}

#[test]
fn resolve_with_defaults_wrapper() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "warp.json",
        r#"{
            "defaults": {
                "File": [
                    { "label": "New Window", "accel": "<Primary>n" },
                    "---",
                    { "label": "Close Tab", "accel": "<Primary>w" }
                ],
                "Edit": [
                    { "label": "Copy", "accel": "<Primary>c" }
                ]
            }
        }"#,
    );

    let items = resolve_config("dev.warp.Warp", None, dir.path()).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].label, "File");
    assert_eq!(items[0].children.len(), 3);
    assert_eq!(items[0].children[1].item_type, "separator");
    assert_eq!(items[1].label, "Edit");
    assert_eq!(items[1].children[0].label, "Copy");
}

#[test]
fn resolve_case_insensitive_filesystem() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "WARP.json",
        r#"{ "defaults": { "File": [{ "label": "New", "accel": "<Primary>n" }] } }"#,
    );

    let items = resolve_config("dev.warp.Warp", None, dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "New");
}

#[test]
fn resolve_no_display_name() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "warp.json",
        r#"{ "defaults": { "File": [{ "label": "New", "accel": "<Primary>n" }] } }"#,
    );

    let items = resolve_config("dev.warp.Warp", None, dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "New");
}

#[test]
fn resolve_bare_app_name() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "firefox.json",
        r#"{ "defaults": { "File": [{ "label": "New Tab", "accel": "<Primary>t" }] } }"#,
    );

    let items = resolve_config("firefox", None, dir.path()).unwrap();
    assert_eq!(items[0].children[0].label, "New Tab");
}

#[test]
fn resolve_nonexistent_dir_returns_none() {
    assert!(
        resolve_config("warp", None, Path::new("/tmp/nonexistent_escapefromny_test")).is_none()
    );
}

#[test]
fn resolve_malformed_json_returns_none() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "warp.json", "{ broken json }}}");
    assert!(resolve_config("dev.warp.Warp", None, dir.path()).is_none());
}

#[test]
fn resolve_empty_defaults_returns_none() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "warp.json", r#"{ "defaults": {} }"#);
    assert!(resolve_config("dev.warp.Warp", None, dir.path()).is_none());
}

#[test]
fn resolve_missing_defaults_key_returns_none() {
    let dir = TempDir::new().unwrap();
    // Old format (no "defaults" wrapper) should no longer load.
    write_config(
        dir.path(),
        "warp.json",
        r#"{ "File": [{ "label": "New", "accel": "<Primary>n" }] }"#,
    );
    assert!(resolve_config("dev.warp.Warp", None, dir.path()).is_none());
}

#[test]
fn resolve_wrong_value_type_returns_none() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "warp.json",
        r#"{ "defaults": { "File": "not an array" } }"#,
    );
    assert!(resolve_config("dev.warp.Warp", None, dir.path()).is_none());
}

#[test]
fn resolve_ignores_non_json_files() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "warp.txt", "{}");
    write_config(dir.path(), "warp.json.bak", "{}");
    assert!(resolve_config("dev.warp.Warp", None, dir.path()).is_none());
}

#[test]
fn resolve_only_separators() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "warp.json",
        r#"{ "defaults": { "File": ["---", "---"] } }"#,
    );

    let items = resolve_config("dev.warp.Warp", None, dir.path()).unwrap();
    assert_eq!(items[0].children.len(), 2);
    assert_eq!(items[0].children[0].item_type, "separator");
    assert_eq!(items[0].children[1].item_type, "separator");
}
