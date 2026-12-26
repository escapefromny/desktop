//! `names.json` format 1 (`{"format": 1, "names": {...}}`) and the
//! unversioned shape: which a file is, what each reads, and the errors of
//! a versioned file, which then names nothing.

use std::path::Path;

use crate::config::display_name::{parse_names, Names, NAMES_FORMAT};

fn parse(text: &str) -> Result<Option<Names>, String> {
    parse_names(text, Path::new("/x/names.json")).map_err(|e| e.to_string())
}

fn names(entries: &[(&str, &str)]) -> Option<Names> {
    Some(
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

#[test]
fn snake_reads_names_format_1() {
    assert_eq!(NAMES_FORMAT, 1);
}

#[test]
fn format_1_holds_the_names_under_names() {
    let text = r#"{"format": 1, "_note": "renames only", "names": {"google-chrome": "Chrome", "com.carriez.flutter_hbb": "RustDesk"}}"#;
    assert_eq!(
        parse(text),
        Ok(names(&[
            ("google-chrome", "Chrome"),
            ("com.carriez.flutter_hbb", "RustDesk")
        ]))
    );
    assert_eq!(parse(r#"{"format": 1, "names": {}}"#), Ok(names(&[])));
}

#[test]
fn an_unversioned_file_reads_as_before() {
    assert_eq!(
        parse(r#"{"google-chrome": "Chrome"}"#),
        Ok(names(&[("google-chrome", "Chrome")]))
    );
    assert_eq!(parse("{}"), Ok(names(&[])));
    // Not an object of strings: names nothing, silently, as before.
    for text in [
        "",
        "not json",
        "[]",
        "\"x\"",
        r#"{"a": 1}"#,
        r#"{"names": {"a": "A"}}"#,
    ] {
        assert_eq!(parse(text), Ok(None), "{text}");
    }
}

#[test]
fn a_string_format_is_an_app_id_in_an_unversioned_file() {
    assert_eq!(
        parse(r#"{"format": "Formatter", "google-chrome": "Chrome"}"#),
        Ok(names(&[
            ("format", "Formatter"),
            ("google-chrome", "Chrome")
        ]))
    );
    // So `"format": "1"` with `names` is an unversioned file that does not
    // parse (an object is not a name): it names nothing.
    assert_eq!(parse(r#"{"format": "1", "names": {"a": "A"}}"#), Ok(None));
}

#[test]
fn an_unknown_format_is_refused_naming_the_file_and_the_version_read() {
    for found in [
        "2",
        "0",
        "-1",
        "1.5",
        "true",
        "null",
        "[1]",
        "100000000000000000000",
    ] {
        let text = format!(r#"{{"format": {found}, "names": {{"a": "A"}}}}"#);
        let shown = serde_json::from_str::<serde_json::Value>(found)
            .unwrap()
            .to_string();
        assert_eq!(
            parse(&text),
            Err(format!(
                "/x/names.json: at format: unsupported format {shown}: this snake reads format 1"
            )),
            "{text}"
        );
    }
}

#[test]
fn errors_of_a_format_1_file() {
    let cases = [
        (r#"{"format": 1}"#, r#"missing "names""#),
        (
            r#"{"format": 1, "names": []}"#,
            "at names: expected an object of app id → name",
        ),
        (
            r#"{"format": 1, "names": "x"}"#,
            "at names: expected an object of app id → name",
        ),
        (
            r#"{"format": 1, "names": {"a": 1}}"#,
            "at names.a: expected the app's name as a string",
        ),
        (
            r#"{"format": 1, "names": {"a": {"b": "c"}}}"#,
            "at names.a: expected the app's name as a string",
        ),
        (
            r#"{"format": 1, "names": {"a": " "}}"#,
            "at names.a: empty name",
        ),
        (
            r#"{"format": 1, "names": {"": "A"}}"#,
            "at names.: empty app id",
        ),
        (
            r#"{"format": 1, "names": {"a": "A"}, "extra": 1}"#,
            "at extra: unknown field (allowed here: format, names)",
        ),
        (
            r#"{"format": 1, "names": {"a": "A"}, "google-chrome": "Chrome"}"#,
            "at google-chrome: unknown field (allowed here: format, names)",
        ),
        (
            r#"{"format": 1, "names": {"Org.A": "A", "org.a": "B"}}"#,
            "the same app id as names.",
        ),
    ];
    for (text, message) in cases {
        let e = parse(text).expect_err(text);
        assert!(e.starts_with("/x/names.json: "), "{e}");
        assert!(e.contains(message), "{text}: {e}");
    }
}

#[test]
fn a_key_written_twice_in_a_format_1_file_is_an_error() {
    let e = parse(r#"{"format": 1, "names": {"a": "A", "a": "B"}}"#).unwrap_err();
    assert!(e.contains("not valid JSON") && e.contains("\"a\""), "{e}");
    // The unversioned shape keeps the last, as before.
    assert_eq!(parse(r#"{"a": "A", "a": "B"}"#), Ok(names(&[("a", "B")])));
}
