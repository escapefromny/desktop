//! `"pass"` and `"ignore"` may appear anywhere except inside a sequence,
//! and a latch branch that a sequence runs is inside that sequence: the
//! sequence goes on after it, so the key cannot both pass and be
//! followed by more output.

mod common;

use cabbie_config::{Action, InputCombo};
use common::*;

const STATES: &str = "[state.flag]\ndefault = true\n";

fn files(action: &str) -> [(&'static str, String); 2] {
    [
        ("settings.toml", STATES.to_owned()),
        (
            "keymaps/t.toml",
            format!("[[keymap]]\nname = \"t\"\n[keymap.map]\nA = {action}\n"),
        ),
    ]
}

fn entry_errors(action: &str) -> Vec<String> {
    let f = files(action);
    errors(&[(f[0].0, &f[0].1), (f[1].0, &f[1].1)])
}

fn entry(action: &str) -> Action {
    let f = files(action);
    let cfg = load(&[(f[0].0, &f[0].1), (f[1].0, &f[1].1)]);
    let combo: InputCombo = "A".parse().unwrap();
    cfg.keymaps()[0].get(&combo).unwrap().clone()
}

#[test]
fn pass_in_a_latch_branch_inside_a_sequence_is_an_error() {
    assert_eq!(
        entry_errors(r#"["A", { latch = "flag", on = "pass", off = "B", then = "keep" }]"#),
        [r#"keymaps/t.toml:4:34: "pass" cannot be part of a sequence"#]
    );
}

#[test]
fn ignore_in_a_latch_branch_inside_a_sequence_is_an_error() {
    assert_eq!(
        entry_errors(r#"["A", { latch = "flag", on = "B", off = "ignore", then = "keep" }]"#),
        [r#"keymaps/t.toml:4:45: "ignore" cannot be part of a sequence"#]
    );
}

#[test]
fn the_rule_reaches_latches_nested_in_latches() {
    let inner = r#"{ latch = "flag", on = "pass", off = "B", then = "keep" }"#;
    let action = format!(r#"["A", {{ latch = "flag", on = {inner}, off = "B", then = "keep" }}]"#);
    assert_eq!(
        entry_errors(&action),
        [r#"keymaps/t.toml:4:57: "pass" cannot be part of a sequence"#]
    );
}

#[test]
fn a_sequence_in_a_latch_branch_still_rejects_pass() {
    assert_eq!(
        entry_errors(r#"{ latch = "flag", on = ["A", "pass"], off = "B", then = "keep" }"#),
        [r#"keymaps/t.toml:4:34: "pass" cannot be part of a sequence"#]
    );
}

#[test]
fn a_sequence_in_a_multitap_element_rejects_pass_in_its_latch() {
    let action =
        r#"{ multitap = [["A", { latch = "flag", on = "pass", off = "B", then = "keep" }], "C"] }"#;
    assert_eq!(
        entry_errors(action),
        [r#"keymaps/t.toml:4:48: "pass" cannot be part of a sequence"#]
    );
}

#[test]
fn pass_and_ignore_in_a_whole_entry_latch_are_fine() {
    let a = entry(r#"{ latch = "flag", on = "pass", off = "ignore", then = "keep" }"#);
    let Action::Latch { on, off, .. } = a else {
        panic!("not a latch: {a:?}")
    };
    assert_eq!(*on, Action::Pass);
    assert_eq!(*off, Action::Ignore);
}

#[test]
fn pass_in_a_multitap_elements_latch_is_fine() {
    let a = entry(
        r#"{ multitap = [{ latch = "flag", on = "pass", off = "B", then = "keep" }, "ignore"] }"#,
    );
    let Action::Multitap(items) = a else {
        panic!("not a multitap: {a:?}")
    };
    assert!(matches!(&items[0], Action::Latch { on, .. } if **on == Action::Pass));
    assert_eq!(items[1], Action::Ignore);
}
