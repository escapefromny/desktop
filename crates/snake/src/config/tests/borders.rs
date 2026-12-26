use tempfile::TempDir;

use super::{parse_obj, write_config};
use crate::config::resolve_border_config;

// --- resolve_border_config ---

#[test]
fn border_config_defaults_only() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15,
                "corner-smoothing": 0.5,
                "border-width": 2
            }
        }"#,
    );

    // No app_id.wm_class match => None (defaults alone aren't overrides)
    assert!(resolve_border_config(
        "com.carriez.flutter_hbb",
        "com.carriez.flutter_hbb",
        Some("rustdesk"),
        dir.path(),
    ).is_none());
}

#[test]
fn border_config_app_id_wm_class_override() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15,
                "corner-smoothing": 0.5,
                "border-width": 2
            },
            "com.carriez.flutter_hbb": {
                "rustdesk": {
                    "border-radius": 0,
                    "corner-smoothing": 0.0,
                    "border-width": 0
                }
            }
        }"#,
    );

    let json = resolve_border_config(
        "com.carriez.flutter_hbb",
        "rustdesk",
        Some("rustdesk"),
        dir.path(),
    )
    .unwrap();
    let obj = parse_obj(&json);
    assert_eq!(obj.get("border-radius").unwrap().as_i64().unwrap(), 0);
    assert!((obj.get("corner-smoothing").unwrap().as_f64().unwrap() - 0.0).abs() < 1e-9);
    assert_eq!(obj.get("border-width").unwrap().as_i64().unwrap(), 0);
}

#[test]
fn border_config_partial_override() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15,
                "corner-smoothing": 0.5,
                "border-width": 2
            },
            "com.carriez.flutter_hbb": {
                "rustdesk": {
                    "border-radius": 0,
                    "padding-top": 4
                }
            }
        }"#,
    );

    let json = resolve_border_config(
        "com.carriez.flutter_hbb",
        "rustdesk",
        Some("rustdesk"),
        dir.path(),
    )
    .unwrap();
    let obj = parse_obj(&json);
    // Overridden:
    assert_eq!(obj.get("border-radius").unwrap().as_i64().unwrap(), 0);
    // Added by wm_class:
    assert_eq!(obj.get("padding-top").unwrap().as_i64().unwrap(), 4);
    // Filled in from defaults:
    assert!((obj.get("corner-smoothing").unwrap().as_f64().unwrap() - 0.5).abs() < 1e-9);
    assert_eq!(obj.get("border-width").unwrap().as_i64().unwrap(), 2);
}

#[test]
fn border_config_no_matching_app_id() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15,
                "border-width": 2
            },
            "some.other.app": {
                "rustdesk": {
                    "border-radius": 100
                }
            }
        }"#,
    );

    // No app_id match => None
    assert!(resolve_border_config(
        "com.carriez.flutter_hbb",
        "rustdesk",
        Some("rustdesk"),
        dir.path(),
    ).is_none());
}

#[test]
fn border_config_app_id_no_matching_wm_class() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15,
                "border-width": 2
            },
            "com.carriez.flutter_hbb": {
                "some-other-wm-class": {
                    "border-radius": 100
                }
            }
        }"#,
    );

    // app_id matches but wm_class doesn't => None
    assert!(resolve_border_config(
        "com.carriez.flutter_hbb",
        "rustdesk",
        Some("rustdesk"),
        dir.path(),
    ).is_none());
}

#[test]
fn border_config_empty_app_id() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15
            },
            "com.carriez.flutter_hbb": {
                "rustdesk": {
                    "border-radius": 0
                }
            }
        }"#,
    );

    // Empty app_id => None
    assert!(resolve_border_config("", "rustdesk", Some("rustdesk"), dir.path()).is_none());
}

#[test]
fn border_config_empty_wm_class() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 15
            },
            "com.carriez.flutter_hbb": {
                "rustdesk": {
                    "border-radius": 0
                }
            }
        }"#,
    );

    // Empty wm_class => None
    assert!(resolve_border_config(
        "com.carriez.flutter_hbb",
        "",
        Some("rustdesk"),
        dir.path(),
    ).is_none());
}

#[test]
fn border_config_no_file() {
    let dir = TempDir::new().unwrap();
    // No config files at all.
    assert!(
        resolve_border_config(
            "com.carriez.flutter_hbb",
            "rustdesk",
            None,
            dir.path()
        )
        .is_none()
    );
}
