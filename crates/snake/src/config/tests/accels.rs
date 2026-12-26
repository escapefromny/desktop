//! The accelerator table's format 1: what loads and every error.

use std::path::Path;

use crate::config::accels::{parse, Entry, Table, FORMAT};

/// A table for `org.example.App` with one build whose entry is `entry`.
pub(super) fn table_with(build_id: &str, entries: &str) -> String {
    format!(
        r#"{{"format": 1, "app_id": "org.example.App", "_note": "a comment",
            "builds": [{{"build_id": "{build_id}", "tool": "snake probe-accels 0.1.0", "date": "2026-12-08",
                         "accels": [{entries}]}}]}}"#
    )
}

fn ok(text: &str) -> Table {
    parse(text, Path::new("t.json")).unwrap_or_else(|e| panic!("{e}"))
}

/// The error's place and message.
fn err(text: &str) -> (String, String) {
    let e = parse(text, Path::new("t.json")).expect_err("an error");
    assert_eq!(e.file, Path::new("t.json"));
    (e.at, e.message)
}

#[test]
fn a_table_loads_with_its_builds_and_canonical_keys() {
    let t = ok(&table_with(
        "0a27a4a6",
        r#"{"action": "win.close-current-view", "accel": "<Control>W"},
           {"action": "doc.sizing-mode", "target": "fit-width", "accel": "w"},
           {"action": "app.preferences", "accel": "<Primary>comma", "_why": "dialog"}"#,
    ));
    assert_eq!(FORMAT, 1);
    assert_eq!(t.app_id, "org.example.App");
    assert_eq!(t.path, Path::new("t.json"));
    let b = &t.builds[0];
    assert_eq!(
        (b.build_id.as_str(), b.tool.as_str(), b.date.as_str()),
        ("0a27a4a6", "snake probe-accels 0.1.0", "2026-12-08")
    );
    let e = |action: &str, target: Option<&str>, accel: &str| Entry {
        action: action.into(),
        target: target.map(Into::into),
        accel: accel.into(),
    };
    assert_eq!(
        b.accels,
        [
            e("win.close-current-view", None, "<Primary>w"),
            e("doc.sizing-mode", Some("fit-width"), "w"),
            e("app.preferences", None, "<Primary>comma")
        ]
    );
    assert_eq!(t.build("0A27A4A6").map(|b| b.accels.len()), Some(3));
    assert!(t.build("0a27a4a7").is_none());
}

#[test]
fn several_builds_and_an_empty_one() {
    let text = r#"{"format": 1, "app_id": "a.b", "builds": [
        {"build_id": "aa", "tool": "t", "date": "2026-01-31", "accels": []},
        {"build_id": "bb", "tool": "t", "date": "2026-12-08", "accels": [{"action": "app.quit", "accel": "<Primary>q"}]}]}"#;
    let t = ok(text);
    assert_eq!(t.builds.len(), 2);
    assert!(t.build("aa").unwrap().accels.is_empty());
}

#[test]
fn the_top_level_is_checked() {
    let cases: &[(&str, (&str, &str))] = &[
        ("[]", ("", "expected an object")),
        (
            r#"{"format": 2, "app_id": "a.b", "builds": []}"#,
            ("format", "unsupported format 2: this snake reads format 1"),
        ),
        (
            r#"{"app_id": "a.b", "builds": []}"#,
            (
                "format",
                "unsupported format none: this snake reads format 1",
            ),
        ),
        (
            r#"{"format": 2, "app_id": "a.b", "builds": [], "keys": []}"#,
            ("format", "unsupported format 2: this snake reads format 1"),
        ),
        (
            r#"{"format": "1", "app_id": "a.b", "builds": []}"#,
            (
                "format",
                "unsupported format \"1\": this snake reads format 1",
            ),
        ),
        (r#"{"format": 1, "builds": []}"#, ("", "missing \"app_id\"")),
        (
            r#"{"format": 1, "app_id": "", "builds": []}"#,
            ("app_id", "empty"),
        ),
        (
            r#"{"format": 1, "app_id": "a b", "builds": []}"#,
            (
                "app_id",
                "\"a b\" is not an app id like \"org.example.App\"",
            ),
        ),
        (
            r#"{"format": 1, "app_id": 5, "builds": []}"#,
            ("app_id", "expected a string"),
        ),
        (
            r#"{"format": 1, "app_id": "a.b"}"#,
            ("", "missing \"builds\""),
        ),
        (
            r#"{"format": 1, "app_id": "a.b", "builds": {}}"#,
            ("builds", "expected a list"),
        ),
        (
            r#"{"format": 1, "app_id": "a.b", "builds": []}"#,
            ("builds", "empty: a table holds at least one build"),
        ),
        (
            r#"{"format": 1, "app_id": "a.b", "builds": [], "menus": []}"#,
            (
                "menus",
                "unknown field (allowed here: format, app_id, builds)",
            ),
        ),
    ];
    for (text, (at, message)) in cases {
        assert_eq!(err(text), (at.to_string(), message.to_string()), "{text}");
    }
}

#[test]
fn a_build_is_checked() {
    let build =
        |fields: &str| format!(r#"{{"format": 1, "app_id": "a.b", "builds": [{{{fields}}}]}}"#);
    let full = r#""tool": "t", "date": "2026-12-08", "accels": []"#;
    let cases: Vec<(String, (&str, &str))> = vec![
        (build(full), ("builds[0]", "missing \"build_id\"")),
        (
            build(&format!(r#""build_id": "ABCD", {full}"#)),
            (
                "builds[0].build_id",
                "\"ABCD\" is not a build-id: lowercase hex, as `file` or `readelf -n` prints it",
            ),
        ),
        (
            build(&format!(r#""build_id": "abc", {full}"#)),
            (
                "builds[0].build_id",
                "\"abc\" is not a build-id: lowercase hex, as `file` or `readelf -n` prints it",
            ),
        ),
        (
            build(&format!(r#""build_id": "xy", {full}"#)),
            (
                "builds[0].build_id",
                "\"xy\" is not a build-id: lowercase hex, as `file` or `readelf -n` prints it",
            ),
        ),
        (
            build(&format!(r#""build_id": "{}", {full}"#, "ab".repeat(65))),
            ("builds[0].build_id", ""),
        ),
        (
            build(r#""build_id": "ab", "date": "2026-12-08", "accels": []"#),
            ("builds[0]", "missing \"tool\""),
        ),
        (
            build(r#""build_id": "ab", "tool": " t", "date": "2026-12-08", "accels": []"#),
            ("builds[0].tool", "has spaces around it"),
        ),
        (
            build(r#""build_id": "ab", "tool": "t", "accels": []"#),
            ("builds[0]", "missing \"date\""),
        ),
        (
            build(r#""build_id": "ab", "tool": "t", "date": "8 Dec 2026", "accels": []"#),
            (
                "builds[0].date",
                "\"8 Dec 2026\" is not a date like \"2026-12-08\"",
            ),
        ),
        (
            build(r#""build_id": "ab", "tool": "t", "date": "2026-13-01", "accels": []"#),
            (
                "builds[0].date",
                "\"2026-13-01\" is not a date like \"2026-12-08\"",
            ),
        ),
        (
            build(r#""build_id": "ab", "tool": "t", "date": "2026-12-32", "accels": []"#),
            (
                "builds[0].date",
                "\"2026-12-32\" is not a date like \"2026-12-08\"",
            ),
        ),
        (
            build(r#""build_id": "ab", "tool": "t", "date": "2026-12-08""#),
            ("builds[0]", "missing \"accels\""),
        ),
        (
            build(
                r#""build_id": "ab", "tool": "t", "date": "2026-12-08", "accels": [], "version": "50""#,
            ),
            (
                "builds[0].version",
                "unknown field (allowed here: build_id, tool, date, accels)",
            ),
        ),
    ];
    for (text, (at, message)) in cases {
        let (got_at, got) = err(&text);
        assert_eq!(got_at, at, "{text}");
        assert!(got.starts_with(message), "{text}: {got}");
    }
    let twice = r#"{"format": 1, "app_id": "a.b", "builds": [
        {"build_id": "ab", "tool": "t", "date": "2026-12-08", "accels": []},
        {"build_id": "ab", "tool": "t", "date": "2026-12-09", "accels": []}]}"#;
    assert_eq!(
        err(twice),
        (
            "builds[1].build_id".into(),
            "the same build-id as builds[0]".into()
        )
    );
}

#[test]
fn an_entry_is_checked() {
    let cases: &[(&str, (&str, &str))] = &[
        (r#""win.close""#, ("builds[0].accels[0]", "expected an object")),
        (r#"{"accel": "<Primary>w"}"#, ("builds[0].accels[0]", "missing \"action\"")),
        (r#"{"action": "close", "accel": "<Primary>w"}"#, ("builds[0].accels[0].action", "\"close\" is not an action name like \"win.close\"")),
        (r#"{"action": "win.close now", "accel": "<Primary>w"}"#, ("builds[0].accels[0].action", "\"win.close now\" is not an action name like \"win.close\"")),
        (r#"{"action": "win.close"}"#, ("builds[0].accels[0]", "missing \"accel\"")),
        (r#"{"action": "win.close", "accel": ""}"#, ("builds[0].accels[0].accel", "empty")),
        (r#"{"action": "win.close", "accel": "<Primary>w <Primary>q"}"#, ("builds[0].accels[0].accel", "\"<Primary>w <Primary>q\" is not one GTK accelerator like \"<Primary><Shift>t\" or \"F11\"")),
        (r#"{"action": "win.close", "accel": "<Primary>w|q"}"#, ("builds[0].accels[0].accel", "\"<Primary>w|q\" is not one GTK accelerator like \"<Primary><Shift>t\" or \"F11\"")),
        (r#"{"action": "win.close", "accel": "Ctrl+W"}"#, ("builds[0].accels[0].accel", "\"Ctrl+W\" is not one GTK accelerator like \"<Primary><Shift>t\" or \"F11\"")),
        (r#"{"action": "win.close", "accel": "<Meta>w"}"#, ("builds[0].accels[0].accel", "\"<Meta>w\" is not one GTK accelerator like \"<Primary><Shift>t\" or \"F11\"")),
        (r#"{"action": "win.tab", "accel": "<alt>0...8"}"#, ("builds[0].accels[0].accel", "\"<alt>0...8\" is not one GTK accelerator like \"<Primary><Shift>t\" or \"F11\"")),
        (r#"{"action": "win.mode", "target": "'dark'", "accel": "<Primary>d"}"#, ("builds[0].accels[0].target", "\"'dark'\" is GVariant text: write the value plain, like \"fit-width\" or \"5\"")),
        (r#"{"action": "win.mode", "target": "", "accel": "<Primary>d"}"#, ("builds[0].accels[0].target", "empty")),
        (r#"{"action": "win.close", "accel": "<Primary>w", "key": "x"}"#, ("builds[0].accels[0].key", "unknown field (allowed here: action, target, accel)")),
        (r#"{"action": "win.close", "accel": "<Primary>w"}, {"action": "win.close", "accel": "<Primary>q"}"#, ("builds[0].accels[1]", "the same action and target as accels[0]")),
    ];
    for (entries, (at, message)) in cases {
        assert_eq!(
            err(&table_with("ab", entries)),
            (at.to_string(), message.to_string()),
            "{entries}"
        );
    }
    // The same action with two targets is two entries.
    let t = ok(&table_with(
        "ab",
        r#"{"action": "win.mode", "target": "a", "accel": "<Primary>1"}, {"action": "win.mode", "target": "b", "accel": "<Primary>2"}"#,
    ));
    assert_eq!(t.builds[0].accels.len(), 2);
}

#[test]
fn a_key_written_twice_in_one_object_is_an_error() {
    let (at, message) = err(&table_with(
        "ab",
        r#"{"action": "win.close", "accel": "<Primary>w", "accel": "<Primary>q"}"#,
    ));
    assert_eq!(at, "");
    assert!(
        message.starts_with("not valid JSON: the key \"accel\" appears twice in one object"),
        "{message}"
    );
    let (_, message) = err(r#"{"format": 1, "format": 1, "app_id": "a.b", "builds": []}"#);
    assert!(message.contains("\"format\" appears twice"), "{message}");
    let (_, message) = err("{\"format\": 1,");
    assert!(message.starts_with("not valid JSON: "), "{message}");
}
