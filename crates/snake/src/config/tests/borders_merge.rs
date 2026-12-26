use tempfile::TempDir;

use super::{parse_obj, write_config};
use crate::config::resolve_border_config;

#[test]
fn border_config_no_defaults_key() {
    let dir = TempDir::new().unwrap();
    // No "defaults" key, but a matching app_id.wm_class entry.
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "com.carriez.flutter_hbb": {
                "rustdesk": {
                    "border-radius": 7,
                    "padding-top": 4
                }
            },
            "some.other.app": {
                "rustdesk": {
                    "border-radius": 99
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
    assert_eq!(obj.get("border-radius").unwrap().as_i64().unwrap(), 7);
    assert_eq!(obj.get("padding-top").unwrap().as_i64().unwrap(), 4);
    // some.other.app values must not leak in.
    assert_eq!(obj.len(), 2);
}

#[test]
fn border_config_multiple_app_ids() {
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
                    "border-radius": 1
                }
            },
            "com.example.other": {
                "rustdesk": {
                    "border-radius": 2
                }
            },
            "org.foo.bar": {
                "rustdesk": {
                    "border-radius": 3
                }
            }
        }"#,
    );

    let json = resolve_border_config(
        "com.example.other",
        "rustdesk",
        Some("rustdesk"),
        dir.path(),
    )
    .unwrap();
    let obj = parse_obj(&json);
    assert_eq!(obj.get("border-radius").unwrap().as_i64().unwrap(), 2);
}

#[test]
fn border_config_multiple_wm_classes() {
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
                    "border-radius": 1
                },
                "rustdesk-remote": {
                    "border-radius": 2
                },
                "another-class": {
                    "border-radius": 3
                }
            }
        }"#,
    );

    let json = resolve_border_config(
        "com.carriez.flutter_hbb",
        "rustdesk-remote",
        Some("rustdesk"),
        dir.path(),
    )
    .unwrap();
    let obj = parse_obj(&json);
    assert_eq!(obj.get("border-radius").unwrap().as_i64().unwrap(), 2);
}

#[test]
fn border_config_all_field_types() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "rustdesk.json",
        r#"{
            "defaults": {
                "border-radius": 20,
                "corner-smoothing": 0.75,
                "border-width": 2,
                "active-border-color": [1.0, 0.5, 0.0, 1.0],
                "inactive-border-color": [0.2, 0.2, 0.2, 0.5],
                "padding-top": -5,
                "padding-right": 10,
                "padding-bottom": 0,
                "padding-left": 0,
                "skip-libadwaita": true,
                "skip-libhandy": false
            },
            "com.carriez.flutter_hbb": {
                "rustdesk": {
                    "border-radius": 8,
                    "corner-smoothing": 0.25,
                    "active-border-color": [0.0, 1.0, 0.0, 1.0],
                    "padding-top": 4,
                    "skip-libadwaita": false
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

    // Overridden by wm_class:
    assert_eq!(obj.get("border-radius").unwrap().as_i64().unwrap(), 8);
    assert!((obj.get("corner-smoothing").unwrap().as_f64().unwrap() - 0.25).abs() < 1e-9);
    assert_eq!(obj.get("padding-top").unwrap().as_i64().unwrap(), 4);
    assert!(!obj.get("skip-libadwaita").unwrap().as_bool().unwrap());

    let active = obj.get("active-border-color").unwrap().as_array().unwrap();
    assert_eq!(active.len(), 4);
    assert!((active[0].as_f64().unwrap() - 0.0).abs() < 1e-9);
    assert!((active[1].as_f64().unwrap() - 1.0).abs() < 1e-9);
    assert!((active[2].as_f64().unwrap() - 0.0).abs() < 1e-9);
    assert!((active[3].as_f64().unwrap() - 1.0).abs() < 1e-9);

    // Filled in from defaults:
    assert_eq!(obj.get("border-width").unwrap().as_i64().unwrap(), 2);
    let inactive = obj.get("inactive-border-color").unwrap().as_array().unwrap();
    assert_eq!(inactive.len(), 4);
    assert!((inactive[3].as_f64().unwrap() - 0.5).abs() < 1e-9);
    assert_eq!(obj.get("padding-right").unwrap().as_i64().unwrap(), 10);
    assert_eq!(obj.get("padding-bottom").unwrap().as_i64().unwrap(), 0);
    assert_eq!(obj.get("padding-left").unwrap().as_i64().unwrap(), 0);
    assert!(!obj.get("skip-libhandy").unwrap().as_bool().unwrap());
}
