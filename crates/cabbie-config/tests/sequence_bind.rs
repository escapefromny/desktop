//! A `bind` inside a sequence (docs/config-extensions.md, A bind at the
//! end of a sequence): it may be the last thing a sequence emits, with
//! only `set` actions after it.

mod common;

use cabbie_config::{Action, InputCombo, OutputChord, SetValue, StateValue, TextValue};
use common::*;

const STATES: &str = "[state.flag]\ndefault = true\n[state.dk]\ndefault = \"\"\n";

fn keymap(rows: &str) -> String {
    format!("[[keymap]]\nname = \"t\"\n[keymap.map]\n{rows}\n")
}

/// The action of `A = <action>`.
fn entry(action: &str) -> Action {
    let cfg = load(&[
        ("settings.toml", STATES),
        ("keymaps/t.toml", &keymap(&format!("A = {action}"))),
    ]);
    let combo: InputCombo = "A".parse().unwrap();
    cfg.keymaps()[0].get(&combo).unwrap().clone()
}

/// The errors for `A = <action>`, without the file and line, which is
/// always `keymaps/t.toml:4`.
fn entry_errors(action: &str) -> Vec<String> {
    errors(&[
        ("settings.toml", STATES),
        ("keymaps/t.toml", &keymap(&format!("A = {action}"))),
    ])
    .into_iter()
    .map(|e| {
        e.strip_prefix("keymaps/t.toml:4:")
            .unwrap_or_else(|| panic!("not on line 4: {e}"))
            .to_owned()
    })
    .collect()
}

const AFTER_BIND: &str = "only `set` can follow a `bind` in a sequence: the bind keeps its modifiers down until the role is released, so it goes last";

fn bind(s: &str) -> Action {
    Action::Bind(s.parse::<OutputChord>().unwrap())
}

fn chord(s: &str) -> Action {
    Action::Chord(s.parse::<OutputChord>().unwrap())
}

fn clear_dk() -> Action {
    let cfg = load(&[("settings.toml", STATES)]);
    Action::Set {
        var: cfg.states().find("dk").unwrap(),
        value: SetValue::Literal(StateValue::Str("".into())),
    }
}

#[test]
fn a_bind_may_end_a_sequence() {
    assert_eq!(
        entry("[{ text = \"x\" }, { bind = \"Alt-Tab\" }]"),
        Action::Sequence(vec![
            Action::Text(TextValue::Literal("x".into())),
            bind("Alt-Tab")
        ])
    );
    assert_eq!(
        entry("[{ bind = \"Alt-Tab\" }]"),
        Action::Sequence(vec![bind("Alt-Tab")])
    );
}

#[test]
fn set_actions_may_follow_the_bind() {
    // The dead-key rows: type the accent, bind, clear the accent.
    let a = entry(
        "[{ unicode = \"$dk\" }, { bind = \"Alt-Grave\" }, { set = \"dk\", value = \"\" }, { set = \"flag\", value = false }]",
    );
    let Action::Sequence(items) = a else {
        panic!("not a sequence: {a:?}");
    };
    assert_eq!(items.len(), 4);
    assert!(matches!(items[0], Action::Unicode(TextValue::State(_))));
    assert_eq!(items[1], bind("Alt-Grave"));
    assert_eq!(items[2], clear_dk());
    assert!(matches!(items[3], Action::Set { .. }));
}

#[test]
fn a_nested_sequence_or_latch_may_end_in_a_bind() {
    assert_eq!(
        entry("[\"B\", [\"C\", { bind = \"Alt-Tab\" }], { set = \"dk\", value = \"\" }]"),
        Action::Sequence(vec![
            chord("B"),
            Action::Sequence(vec![chord("C"), bind("Alt-Tab")]),
            clear_dk(),
        ])
    );
    assert!(matches!(
        entry(
            "[\"B\", { latch = \"flag\", on = [\"C\", { bind = \"Alt-Tab\" }], off = \"D\", then = \"keep\" }, { set = \"dk\", value = \"\" }]"
        ),
        Action::Sequence(ref s) if s.len() == 3
    ));
}

#[test]
fn branches_and_multitap_elements_may_be_sequences_ending_in_a_bind() {
    assert!(matches!(
        entry(
            "{ latch = \"flag\", on = [{ set = \"flag\", value = true }, { bind = \"Alt-Tab\" }], off = \"B\", then = \"toggle\" }"
        ),
        Action::Latch { .. }
    ));
    assert_eq!(
        entry("{ multitap = [[\"B\", { bind = \"Alt-Tab\" }], \"C\"] }"),
        Action::Multitap(vec![
            Action::Sequence(vec![chord("B"), bind("Alt-Tab")]),
            chord("C")
        ])
    );
}

#[test]
fn nothing_but_set_may_follow_the_bind() {
    // Column 28 is the element after `A = [{ bind = "Alt-Tab" }, `.
    for (after, col) in [
        ("\"B\"", 28),
        ("{ bind = \"Alt-Grave\" }", 28),
        ("{ sleep_ms = 5 }", 28),
        ("{ text = \"x\" }", 28),
        ("{ unicode = \"x\" }", 28),
        ("{ notify = \"x\" }", 28),
        ("{ exec = [\"true\"] }", 28),
        ("{ builtin = \"diagnostics\" }", 28),
        ("\"launcher\"", 28),
        ("[{ set = \"dk\", value = \"\" }]", 28),
        (
            "{ latch = \"flag\", on = { set = \"dk\", value = \"\" }, off = \"B\", then = \"keep\" }",
            28,
        ),
    ] {
        assert_eq!(
            entry_errors(&format!("[{{ bind = \"Alt-Tab\" }}, {after}]")),
            [format!("{col}: {AFTER_BIND}")],
            "after {after}"
        );
    }
}

#[test]
fn every_element_after_the_bind_is_reported() {
    assert_eq!(
        entry_errors("[{ bind = \"Alt-Tab\" }, { set = \"dk\", value = \"\" }, \"B\", \"C\"]"),
        [format!("56: {AFTER_BIND}"), format!("61: {AFTER_BIND}")]
    );
}

#[test]
fn a_bind_inside_a_nested_sequence_or_latch_counts() {
    assert_eq!(
        entry_errors("[[\"B\", { bind = \"Alt-Tab\" }], \"C\"]"),
        [format!("35: {AFTER_BIND}")]
    );
    assert_eq!(
        entry_errors(
            "[{ latch = \"flag\", on = \"B\", off = { bind = \"Alt-Tab\" }, then = \"keep\" }, \"C\"]"
        ),
        [format!("79: {AFTER_BIND}")]
    );
    // Inside the nested sequence itself.
    assert_eq!(
        entry_errors("[[{ bind = \"Alt-Tab\" }, \"B\"]]"),
        [format!("29: {AFTER_BIND}")]
    );
}

#[test]
fn a_latch_branch_sequence_follows_the_same_rule() {
    assert_eq!(
        entry_errors(
            "{ latch = \"flag\", on = [{ bind = \"Alt-Tab\" }, \"B\"], off = \"C\", then = \"keep\" }"
        ),
        [format!("51: {AFTER_BIND}")]
    );
    assert_eq!(
        entry_errors("{ multitap = [[{ bind = \"Alt-Tab\" }, \"B\"], \"C\"] }"),
        [format!("42: {AFTER_BIND}")]
    );
}

#[test]
fn an_element_that_is_wrong_anyway_is_reported_once() {
    // The broken chord is its own error, not also an after-bind one.
    assert_eq!(
        entry_errors("[{ bind = \"Alt-Tab\" }, \"Ctrl-Nope\"]"),
        ["34: unknown key `Nope`"]
    );
    // A bind that does not parse does not start a bind.
    assert_eq!(
        entry_errors("[{ bind = \"A\" }, \"B\"]"),
        ["15: `bind` holds output modifiers, and `A` has none"]
    );
}

#[test]
fn the_rule_is_per_sequence_not_per_entry() {
    // A bind in one multitap element does not constrain another.
    assert!(matches!(
        entry("{ multitap = [[\"B\", { bind = \"Alt-Tab\" }], [\"C\", \"D\"]] }"),
        Action::Multitap(_)
    ));
    // Nor does a bind in a sequence nested before a set constrain the set.
    assert!(matches!(
        entry("[[{ bind = \"Alt-Tab\" }], { set = \"flag\", value = false }]"),
        Action::Sequence(_)
    ));
}
