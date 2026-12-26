//! Border config format 1 (`{"format": 1, "defaults": {...}, "apps":
//! {...}}`) and the unversioned shape: which a file is, what each gives a
//! window, and the errors of a versioned file, which is then not used.

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::config::borders::{parse, BorderFile, BORDERS_FORMAT};

fn load(text: &str) -> Result<Option<BorderFile>, String> {
    parse(text, Path::new("/x/viewer.json")).map_err(|e| e.to_string())
}

fn settings(text: &str, app_id: &str, wm_class: &str) -> Option<Value> {
    load(text)
        .unwrap()
        .unwrap()
        .settings(app_id, wm_class)
        .map(Value::Object)
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

const V1: &str = r#"{
    "format": 1,
    "_note": "padding for the remote desktop",
    "defaults": { "border-width": 2, "padding-top": 1 },
    "apps": {
        "rustdesk": { "rustdesk": { "padding-top": 4 }, "other": {} },
        "defaults": { "x": { "border-radius": 3 } }
    }
}"#;

#[test]
fn snake_reads_borders_format_1() {
    assert_eq!(BORDERS_FORMAT, 1);
}

#[test]
fn format_1_holds_the_apps_under_apps() {
    assert_eq!(
        settings(V1, "rustdesk", "rustdesk"),
        Some(json!({"border-width": 2, "padding-top": 4}))
    );
    assert_eq!(
        settings(V1, "rustdesk", "other"),
        Some(json!({"border-width": 2, "padding-top": 1}))
    );
    // An app id that is a field name of the unversioned shape is just an app.
    assert_eq!(
        settings(V1, "defaults", "x"),
        Some(json!({"border-width": 2, "padding-top": 1, "border-radius": 3}))
    );
    for (app, class) in [
        ("rustdesk", "nope"),
        ("nope", "rustdesk"),
        ("", "rustdesk"),
        ("rustdesk", ""),
        ("apps", "rustdesk"),
    ] {
        assert_eq!(settings(V1, app, class), None, "{app}/{class}");
    }
    let file = load(r#"{"format": 1, "apps": {"a": {"b": {"border-width": 1}}}}"#)
        .unwrap()
        .unwrap();
    assert_eq!(file.defaults, Map::new(), "defaults are optional");
    assert_eq!(
        file.settings("a", "b"),
        Some(obj(json!({"border-width": 1})))
    );
}

#[test]
fn an_unversioned_file_reads_as_before() {
    let text = r#"{"defaults": {"border-width": 2}, "rustdesk": {"rustdesk": {"padding-top": 4}}, "note": 1}"#;
    assert_eq!(
        settings(text, "rustdesk", "rustdesk"),
        Some(json!({"border-width": 2, "padding-top": 4}))
    );
    assert_eq!(settings(text, "note", "x"), None);
    // `defaults` is also an app id there, as before.
    let text = r#"{"defaults": {"x": {"border-width": 5}}}"#;
    assert_eq!(
        settings(text, "defaults", "x"),
        Some(json!({"x": {"border-width": 5}, "border-width": 5}))
    );
    // Unparsable, or not an object: no file, silently.
    for text in ["", "{", "[]", "1", "null"] {
        assert_eq!(load(text), Ok(None), "{text}");
    }
}

#[test]
fn an_object_format_is_an_app_id_in_an_unversioned_file() {
    let text = r#"{"format": {"format": {"border-width": 7}}}"#;
    assert_eq!(
        settings(text, "format", "format"),
        Some(json!({"border-width": 7}))
    );
}

#[test]
fn an_unknown_format_is_refused_naming_the_file_and_the_version_read() {
    for found in ["2", "0", "-1", "1.5", "\"1\"", "true", "null", "[1]"] {
        let text = format!(r#"{{"format": {found}, "apps": {{}}}}"#);
        let shown = serde_json::from_str::<Value>(found).unwrap().to_string();
        assert_eq!(
            load(&text),
            Err(format!(
                "/x/viewer.json: at format: unsupported format {shown}: this snake reads format 1"
            )),
            "{text}"
        );
    }
}

#[test]
fn errors_of_a_format_1_file() {
    let cases = [
        (r#"{"format": 1}"#, r#"missing "apps""#),
        (r#"{"format": 1, "defaults": {}}"#, r#"missing "apps""#),
        (
            r#"{"format": 1, "apps": []}"#,
            "at apps: expected an object: app id → WM_CLASS → settings",
        ),
        (
            r#"{"format": 1, "apps": {}, "defaults": 2}"#,
            "at defaults: expected an object: the settings for every window",
        ),
        (
            r#"{"format": 1, "apps": {"a": 1}}"#,
            "at apps.a: expected an object: WM_CLASS → settings",
        ),
        (
            r#"{"format": 1, "apps": {"a": {"b": [1]}}}"#,
            "at apps.a.b: expected an object: the window's settings",
        ),
        (
            r#"{"format": 1, "apps": {"": {}}}"#,
            "at apps.: empty app id",
        ),
        (
            r#"{"format": 1, "apps": {"a": {"": {}}}}"#,
            "at apps.a.: empty WM_CLASS",
        ),
        (
            r#"{"format": 1, "apps": {}, "rustdesk": {"rustdesk": {}}}"#,
            "at rustdesk: unknown field (allowed here: format, defaults, apps)",
        ),
        (
            r#"{"format": 1, "apps": {"a": {}, "a": {}}}"#,
            "not valid JSON",
        ),
    ];
    for (text, message) in cases {
        let e = load(text).expect_err(text);
        assert!(e.starts_with("/x/viewer.json: "), "{e}");
        assert!(e.contains(message), "{text}: {e}");
    }
}

#[test]
fn settings_are_passed_on_as_written() {
    // Names and values are the extension's business, as before.
    let text = r#"{"format": 1, "apps": {"a": {"b": {"no-such-setting": [1, "x"], "border-width": "wide"}}}}"#;
    assert_eq!(
        settings(text, "a", "b"),
        Some(json!({"no-such-setting": [1, "x"], "border-width": "wide"}))
    );
}
