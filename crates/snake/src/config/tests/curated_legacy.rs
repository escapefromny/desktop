//! The legacy format still loads, exactly as earlier snakes read it.

use std::path::Path;

use tempfile::TempDir;

use super::{curated, load_error, menus, write_config, LEGACY_CHROME};
use crate::config::curated::{parse, Format};
use crate::config::resolve_config;
use crate::menu::wire::{from_wire, Origin};
use crate::menu::{Item, Source};

#[test]
fn a_legacy_file_loads_untagged_in_file_order() {
    let c = curated(
        r#"{"defaults": {
            "Tools": [{"label": "Run", "accel": "F5"}],
            "File": [{"label": "New", "accel": "<Primary>n"}, "---", {"label": "Docs", "url": "https://example.org/"}]
        }}"#,
    );
    assert_eq!(c.format, Format::Legacy);
    assert_eq!(c.menus.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["Tools", "File"]);
    // Legacy menus carry no role: the frame detects it from the label.
    assert!(c.menus.iter().all(|m| m.role.is_none()));
    let file = &c.menus[1].children;
    assert_eq!(file[0], Item::keys("New", "<Primary>n").with_provenance("curated"));
    assert!(file[1].is_separator());
    assert_eq!(file[2].sources, [Source::Url("https://example.org/".into())]);
}

#[test]
fn a_file_with_defaults_is_legacy_even_with_a_format_key() {
    // M1-6: earlier snakes ignored a legacy file's unknown `format` key, so
    // it still loads as legacy, whatever the key holds.
    for format in ["\"mine\"", "1", "2", "null"] {
        let c = curated(&format!(r#"{{"format": {format}, "defaults": {{"Tools": [{{"label": "Run", "accel": "F5"}}]}}}}"#));
        assert_eq!(c.format, Format::Legacy, "format {format}");
        assert_eq!(c.menus[0].children[0], Item::keys("Run", "F5").with_provenance("curated"));
    }
    // `defaults` decides even beside a `menus` list: format 2 never has one.
    let c = curated(r#"{"format": 2, "menus": [1], "defaults": {"M": [{"label": "X", "accel": "F1"}]}}"#);
    assert_eq!((c.format, c.menus[0].label.as_str()), (Format::Legacy, "M"));
    // A format 2 file is one with `format` and no `defaults`.
    let c = curated(r#"{"format": 2, "menus": [{"role": "none", "label": "M", "items": [{"label": "X", "accel": "F1"}]}]}"#);
    assert_eq!(c.format, Format::V2);
}

#[test]
fn legacy_sources_run_url_then_exec_then_the_keystroke() {
    let m = menus(r#"{"defaults": {"M": [{"label": "All", "accel": "F1", "exec": "x", "url": "u:"}]}}"#);
    let item = &m[0].children[0];
    assert_eq!(item.sources, [Source::Url("u:".into()), Source::Exec("x".into()), Source::Keys { accel: "F1".into() }]);
    assert_eq!(item.accel, "F1");
}

#[test]
fn legacy_stays_lenient_as_before() {
    // Unknown fields and siblings of "defaults" are ignored; strings other
    // than "---" are skipped; an entry with only a label is kept (it has
    // no way to run, as before).
    let m = menus(
        r#"{"defaults": {"File": [{"label": "New", "accel": "<Primary>n", "icon": "x"}, "--", "===", {"label": "Bare"}]},
            "org.example.App.main": {"File": []}, "version": 1}"#,
    );
    let file = &m[0].children;
    assert_eq!(file.len(), 2);
    assert_eq!(file[0].label, "New");
    assert_eq!(file[1].label, "Bare");
    assert!(file[1].sources.is_empty());
}

#[test]
fn an_empty_legacy_file_is_no_menu() {
    assert_eq!(parse(r#"{"defaults": {}}"#, Path::new("t.json")), Ok(None));
}

#[test]
fn legacy_errors_name_the_place() {
    let e = load_error(r#"{"defaults": []}"#);
    assert_eq!(e.at, "defaults");
    let e = load_error(r#"{"defaults": {"File": {"label": "x"}}}"#);
    assert_eq!((e.at.as_str(), e.message.as_str()), ("defaults[\"File\"]", "expected a list of entries"));
    let e = load_error(r#"{"defaults": {"File": ["---"], "My Edit": ["---", {"accel": "F1"}]}}"#);
    assert_eq!(e.at, "defaults[\"My Edit\"][1]");
    let e = load_error(r#"{"defaults": {"File": [{"label": 3}]}}"#);
    assert_eq!(e.at, "defaults[\"File\"][0]");
    let e = load_error(r#"{"defaults": {"File": [{"label": "X", "url": 4}]}}"#);
    assert_eq!(e.at, "defaults[\"File\"][0]");
}

#[test]
fn legacy_loads_exactly_what_resolve_config_served() {
    // The daemon serves curated menus through resolve_config + from_wire
    // until M1b; the loader must agree with it item for item.
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "google-chrome.json", LEGACY_CHROME);
    let served: Vec<Item> = resolve_config("google-chrome", None, dir.path())
        .unwrap()
        .iter()
        .map(|m| from_wire(m, Origin::Curated))
        .collect();
    assert_eq!(menus(LEGACY_CHROME), served);
    assert_eq!(served.len(), 7);
}
