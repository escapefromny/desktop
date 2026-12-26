//! Format 2 validation: every error names the file and the place in the
//! JSON, and nothing panics.

use std::path::Path;

use super::load_error;
use crate::config::curated::{load, parse};

/// A file with one menu whose single entry is `entry`.
fn with_entry(entry: &str) -> String {
    format!(r#"{{"format": 2, "menus": [{{"role": "file", "label": "File", "items": [{entry}]}}]}}"#)
}

/// Asserts `text` fails at `at` with a message containing `says`.
#[track_caller]
fn fails(text: &str, at: &str, says: &str) {
    let e = load_error(text);
    assert_eq!(e.at, at, "{e}");
    assert!(e.message.contains(says), "{e:?} should say {says:?}");
    assert_eq!(e.file, Path::new("test.json"));
}

#[test]
fn whole_file_errors() {
    fails("{", "", "not valid JSON");
    fails("", "", "not valid JSON");
    fails("[]", "", "expected a JSON object");
    fails("\"x\"", "", "expected a JSON object");
    fails("{}", "", "not a menu file");
    fails(r#"{"menus": []}"#, "", "not a menu file");
}

#[test]
fn top_level_errors() {
    fails(r#"{"format": 3, "menus": []}"#, "format", "unsupported format 3");
    fails(r#"{"format": "2", "menus": []}"#, "format", "unsupported format \"2\"");
    fails(r#"{"format": 2.5, "menus": []}"#, "format", "unsupported format");
    fails(r#"{"format": 1, "menus": []}"#, "format", "unsupported format 1: this snake reads format 2");
    fails(r#"{"format": null, "menus": []}"#, "format", "unsupported format null: this snake reads format 2");
}

#[test]
fn a_file_of_another_version_is_refused_as_such_whatever_its_fields() {
    let e = load_error(r#"{"format": 3, "menus": [], "toolbar": {}}"#);
    assert_eq!(e.to_string(), "test.json: at format: unsupported format 3: this snake reads format 2");
    assert_eq!(crate::config::curated::MENUS_FORMAT, 2);
    fails(r#"{"format": 2}"#, "", "missing \"menus\"");
    fails(r#"{"format": 2, "menus": {}}"#, "menus", "expected a list");
    fails(r#"{"format": 2, "menus": []}"#, "menus", "no menus");
}

#[test]
fn menu_errors() {
    fails(r#"{"format": 2, "menus": [1]}"#, "menus[0]", "expected an object");
    fails(r#"{"format": 2, "menus": [{"label": "File", "items": ["---"]}]}"#, "menus[0]", "missing \"role\"");
    fails(r#"{"format": 2, "menus": [{"role": "File", "label": "File", "items": []}]}"#, "menus[0].role", "unknown role \"File\"");
    fails(r#"{"format": 2, "menus": [{"role": "tools", "label": "T", "items": []}]}"#, "menus[0].role", "unknown role");
    fails(r#"{"format": 2, "menus": [{"role": null, "label": "T", "items": []}]}"#, "menus[0].role", "expected a string");
    fails(r#"{"format": 2, "menus": [{"role": "none", "items": [{"label": "X", "accel": "F1"}]}]}"#, "menus[0]", "missing \"label\"");
    fails(r#"{"format": 2, "menus": [{"role": "none", "label": 7, "items": []}]}"#, "menus[0].label", "expected a string");
    // M1-2: a blank label would put an empty title on the bar.
    fails(r#"{"format": 2, "menus": [{"role": "none", "label": "  ", "items": ["---"]}]}"#, "menus[0].label", "empty");
    fails(r#"{"format": 2, "menus": [{"role": "file", "label": "", "items": ["---"]}]}"#, "menus[0].label", "empty");
    fails(r#"{"format": 2, "menus": [{"role": "none", "label": "T"}]}"#, "menus[0]", "missing \"items\"");
    fails(r#"{"format": 2, "menus": [{"role": "none", "label": "T", "items": []}]}"#, "menus[0].items", "empty");
    fails(r#"{"format": 2, "menus": [{"role": "none", "label": "T", "items": "---"}]}"#, "menus[0].items", "expected a list");
    fails(r#"{"format": 2, "menus": [{"role": "none", "label": "T", "colour": 1, "items": ["---"]}]}"#, "menus[0].colour", "unknown field");
}

#[test]
fn entry_errors() {
    fails(&with_entry("3"), "menus[0].items[0]", "expected an item object or \"---\"");
    fails(&with_entry("null"), "menus[0].items[0]", "expected an item object");
    fails(&with_entry(r#""--""#), "menus[0].items[0]", "only \"---\"");
    fails(&with_entry(r#"{"accel": "F1"}"#), "menus[0].items[0]", "missing \"label\"");
    fails(&with_entry(r#"{"label": " ", "accel": "F1"}"#), "menus[0].items[0].label", "empty");
    fails(&with_entry(r#"{"label": ["X"], "accel": "F1"}"#), "menus[0].items[0].label", "expected a string");
    fails(&with_entry(r#"{"label": "X"}"#), "menus[0].items[0]", "no way to run the item");
    fails(&with_entry(r#"{"label": "X", "sources": []}"#), "menus[0].items[0]", "no way to run the item");
    fails(&with_entry(r#"{"label": "X", "sources": {"url": "u:"}}"#), "menus[0].items[0].sources", "expected a list");
    fails(&with_entry(r#"{"label": "X", "accel": 5}"#), "menus[0].items[0].accel", "expected a string");
    // The legacy item fields are not v2 ones: the typo-proofing catches a
    // half-converted file.
    fails(&with_entry(r#"{"label": "X", "url": "https://example.org/"}"#), "menus[0].items[0].url", "unknown field");
    fails(&with_entry(r#"{"label": "X", "exec": "true"}"#), "menus[0].items[0].exec", "unknown field");
}

#[test]
fn submenu_errors() {
    fails(&with_entry(r#"{"items": ["---"]}"#), "menus[0].items[0]", "missing \"label\"");
    fails(&with_entry(r#"{"label": "S", "items": []}"#), "menus[0].items[0].items", "empty");
    fails(&with_entry(r#"{"label": "S", "accel": "F1", "items": ["---"]}"#), "menus[0].items[0].accel", "unknown field");
    fails(&with_entry(r#"{"label": "S", "sources": [], "items": ["---"]}"#), "menus[0].items[0].sources", "unknown field");
    let deep = r#"{"label": "S", "items": ["---", {"label": "T", "items": [{"label": "U", "sources": [{"acton": "win.u"}]}]}]}"#;
    fails(&with_entry(deep), "menus[0].items[0].items[1].items[0].sources[0].acton", "unknown field");
}

#[test]
fn source_errors() {
    let source = |s: &str| with_entry(&format!(r#"{{"label": "X", "sources": [{{"keys": "F1"}}, {s}]}}"#));
    let at = "menus[0].items[0].sources[1]";
    fails(&source("\"F1\""), at, "expected an object");
    fails(&source("{}"), at, "exactly one of");
    fails(&source(r#"{"keys": "F1", "url": "u:"}"#), at, "exactly one of");
    fails(&source(r#"{"target": "'a'"}"#), at, "exactly one of");
    fails(&source(r#"{"keys": "F1", "target": "'a'"}"#), &format!("{at}.target"), "only with \"action\"");
    fails(&source(r#"{"action": "win.a", "target": 1}"#), &format!("{at}.target"), "expected a string");
    // M1-3: GVariant text would reach the app quoted, or not parse.
    for gvariant in [
        r"'pdf'", r#"\"pdf\""#, "''", "int32 5", "uint64 7", "byte 0x41", "double 1.5", "@s 'x'", "boolean true",
        "@i 5", "string 'pdf'",
    ] {
        let text = source(&format!(r#"{{"action": "win.a", "target": "{gvariant}"}}"#));
        fails(&text, &format!("{at}.target"), "is GVariant text: write the value plain");
    }
    fails(&source(r#"{"action": ""}"#), &format!("{at}.action"), "empty");
    fails(&source(r#"{"url": "  "}"#), &format!("{at}.url"), "empty");
    fails(&source(r#"{"exec": ""}"#), &format!("{at}.exec"), "empty");
    fails(&source(r#"{"exec": true}"#), &format!("{at}.exec"), "expected a string");
    for name in ["save", ".save", "win.", "win.save as"] {
        fails(&source(&format!(r#"{{"action": "{name}"}}"#)), &format!("{at}.action"), "not an action name");
    }
    fails(&source(r#"{"action": "win.a", "label": "x"}"#), &format!("{at}.label"), "unknown field");
}

#[test]
fn keystrokes_must_be_gtk_accelerators() {
    for bad in ["Ctrl+C", "<Bogus>a", "<Primary>", " <Primary>a", "<Primary", "Alt+Left"] {
        let accel = with_entry(&format!(r#"{{"label": "X", "accel": "{bad}"}}"#));
        fails(&accel, "menus[0].items[0].accel", "not a GTK accelerator");
        let keys = with_entry(&format!(r#"{{"label": "X", "sources": [{{"keys": "{bad}"}}]}}"#));
        fails(&keys, "menus[0].items[0].sources[0].keys", "not a GTK accelerator");
    }
}

#[test]
fn the_error_names_the_file_and_the_place() {
    let e = parse(&with_entry("3"), Path::new("/x/menus/foo.json")).unwrap_err();
    assert_eq!(e.to_string(), "/x/menus/foo.json: at menus[0].items[0]: expected an item object or \"---\"");
    let e = parse("[]", Path::new("/x/foo.json")).unwrap_err();
    assert_eq!(e.to_string(), "/x/foo.json: expected a JSON object at the top");
    let e = parse("{\n  \"format\": 2,\n  oops\n}", Path::new("f.json")).unwrap_err();
    assert!(e.to_string().contains("line 3"), "{e}");
}

#[test]
fn an_unreadable_file_is_an_error_not_a_panic() {
    let dir = tempfile::TempDir::new().unwrap();
    let missing = dir.path().join("nope.json");
    let e = load(&missing).unwrap_err();
    assert_eq!(e.file, missing);
    assert!(e.message.contains("cannot read"), "{e}");
    // A directory named like a menu file.
    std::fs::create_dir(dir.path().join("dir.json")).unwrap();
    assert!(load(&dir.path().join("dir.json")).unwrap_err().message.contains("cannot read"));
    // Not UTF-8.
    std::fs::write(dir.path().join("bin.json"), [0xff, 0xfe, 0x00]).unwrap();
    assert!(load(&dir.path().join("bin.json")).is_err());
}
