//! Every case of `protocol-fixtures.jsonl`, as the TypeScript end's tests
//! check them too.
use std::collections::BTreeSet;

use serde_json::Value;

use super::support::{PROTOCOL_MD, cases, header, reencode, same};
use crate::protocol::{EXIT_PROTOCOL, MAX_DEPTH, MAX_LINE_BYTES, Reject, VERSION};

#[test]
fn the_header_is_this_end() {
    let h = header();
    assert_eq!(h["version"], VERSION);
    assert_eq!(h["maxLineBytes"], MAX_LINE_BYTES);
    assert_eq!(h["maxDepth"], MAX_DEPTH);
    assert_eq!(h["exitProtocol"], EXIT_PROTOCOL);
}

#[test]
fn the_description_names_the_same_version_and_caps() {
    assert!(PROTOCOL_MD.contains(&format!("The protocol version is **{VERSION}**.")));
    assert!(PROTOCOL_MD.contains(&format!("**{MAX_LINE_BYTES}** bytes")));
    assert!(PROTOCOL_MD.contains(&format!("**{MAX_DEPTH}** deep")));
}

#[test]
fn every_good_line_decodes_and_encodes_to_the_same_json() {
    for case in cases().iter().filter(|c| c.expect == "ok") {
        let line = reencode(&case.from, &case.bytes)
            .unwrap_or_else(|e| panic!("case {}: {e}", case.number));
        let encoded: Value = serde_json::from_str(&line).unwrap();
        let want = case
            .canonical
            .clone()
            .unwrap_or_else(|| String::from_utf8(case.bytes.clone()).unwrap());
        let want: Value = serde_json::from_str(&want).unwrap();
        assert!(
            same(&encoded, &want),
            "case {}: encoded {encoded}, want {want}",
            case.number
        );
    }
}

#[test]
fn every_bad_line_is_rejected_for_its_reason() {
    for case in cases().iter().filter(|c| c.expect != "ok") {
        let want = Reject::from_name(&case.expect)
            .unwrap_or_else(|| panic!("case {}: no class {}", case.number, case.expect));
        let got =
            reencode(&case.from, &case.bytes).expect_err(&format!("case {} decoded", case.number));
        assert_eq!(got.reject, want, "case {}: {got}", case.number);
        assert_eq!(got.at, case.at, "case {}: {got}", case.number);
        assert_eq!(
            got.at.is_some(),
            want == Reject::BadField,
            "case {}: only a bad field has a path",
            case.number
        );
    }
}

/// The types a direction has, from one good line each.
fn types(from: &str) -> BTreeSet<String> {
    cases()
        .iter()
        .filter(|c| c.from == from && c.expect == "ok" && c.canonical.is_none())
        .map(|c| {
            serde_json::from_slice::<Value>(&c.bytes).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect()
}

#[test]
fn every_message_has_a_good_line() {
    let host = [
        "hello",
        "config",
        "screen",
        "tiles",
        "stack",
        "subfolder",
        "menu",
        "gap",
        "close",
        "launched",
        "ping",
    ];
    let program = [
        "hello",
        "click",
        "drop-files",
        "ask-menu",
        "command",
        "open-item",
        "enter-folder",
        "show-folder",
        "show-apps",
        "arrange",
        "remove",
        "shape",
        "pong",
    ];
    assert_eq!(types("host"), host.iter().map(|s| s.to_string()).collect());
    assert_eq!(
        types("program"),
        program.iter().map(|s| s.to_string()).collect()
    );
}

#[test]
fn every_class_has_a_bad_line_in_each_direction() {
    for from in ["host", "program"] {
        let seen: BTreeSet<String> = cases()
            .into_iter()
            .filter(|c| c.from == from && c.expect != "ok")
            .map(|c| c.expect)
            .collect();
        let all: BTreeSet<String> = Reject::ALL.iter().map(|r| r.name().to_string()).collect();
        assert_eq!(seen, all, "{from}");
    }
}
