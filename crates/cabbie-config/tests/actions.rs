//! Every action form, parsed from a keymap entry.

mod common;

use std::time::Duration;

use cabbie_config::{
    Action, Builtin, Config, InputCombo, LatchThen, OutputChord, SetValue, StateValue, TextValue,
};
use common::*;

pub const STATES: &str =
    "[state.flag]\ndefault = true\n[state.dk]\ndefault = \"\"\n[state.other]\ndefault = \"x\"\n";

/// Loads one keymap whose single entry is `A = <action>`.
fn entry_config(action: &str) -> Config {
    let keymap = format!("[[keymap]]\nname = \"t\"\n[keymap.map]\nA = {action}\n");
    load(&[("settings.toml", STATES), ("keymaps/t.toml", &keymap)])
}

fn entry(action: &str) -> Action {
    let cfg = entry_config(action);
    let combo: InputCombo = "A".parse().unwrap();
    cfg.keymaps()[0].get(&combo).unwrap().clone()
}

fn chord(s: &str) -> Action {
    Action::Chord(s.parse::<OutputChord>().unwrap())
}

#[test]
fn chords_and_keywords() {
    assert_eq!(entry("\"Ctrl-Shift-T\""), chord("Shift-Ctrl-T"));
    assert_eq!(entry("\"Enter\""), chord("ENTER"));
    assert_eq!(entry("\"ignore\""), Action::Ignore);
    assert_eq!(entry("\"pass\""), Action::Pass);
    assert_eq!(entry("\"launcher\""), Action::Launcher);
}

#[test]
fn sequences_nest_and_sleep_inside() {
    assert_eq!(
        entry("[\"Ctrl-T\", { sleep_ms = 50 }, [\"A\", { text = \"hi\" }], \"launcher\"]"),
        Action::Sequence(vec![
            chord("Ctrl-T"),
            Action::Sleep(Duration::from_millis(50)),
            Action::Sequence(vec![
                chord("A"),
                Action::Text(TextValue::Literal("hi".into()))
            ]),
            Action::Launcher,
        ])
    );
    assert_eq!(
        entry("[{ sleep_ms = 0 }, { sleep_ms = 2000 }]"),
        Action::Sequence(vec![
            Action::Sleep(Duration::ZERO),
            Action::Sleep(Duration::from_secs(2))
        ])
    );
}

#[test]
fn bind_holds_modifiers() {
    assert_eq!(
        entry("{ bind = \"Alt-Tab\" }"),
        Action::Bind("Alt-Tab".parse().unwrap())
    );
}

#[test]
fn text_and_unicode() {
    assert_eq!(
        entry("{ text = \"Hello, World!\\n\\t~\" }"),
        Action::Text(TextValue::Literal("Hello, World!\n\t~".into()))
    );
    assert_eq!(
        entry("{ unicode = \"é→😀\" }"),
        Action::Unicode(TextValue::Literal("é→😀".into()))
    );
    assert_eq!(
        entry("{ text = \"$$HOME\" }"),
        Action::Text(TextValue::Literal("$HOME".into())),
        "`$$` escapes a literal `$`"
    );
    assert_eq!(
        entry("{ text = \"$5 and $\" }"),
        Action::Text(TextValue::Literal("$5 and $".into())),
        "a `$` not followed by a name is literal"
    );
}

#[test]
fn text_and_unicode_read_string_state() {
    let cfg = entry_config("[{ text = \"$dk\" }, { unicode = \"$other\" }]");
    let dk = cfg.states().find("dk").unwrap();
    let other = cfg.states().find("other").unwrap();
    let combo: InputCombo = "A".parse().unwrap();
    assert_eq!(
        cfg.keymaps()[0].get(&combo).unwrap(),
        &Action::Sequence(vec![
            Action::Text(TextValue::State(dk)),
            Action::Unicode(TextValue::State(other)),
        ])
    );
}

#[test]
fn set_literal_and_copy() {
    let cfg = entry_config(
        "[{ set = \"flag\", value = false }, { set = \"dk\", value = \"´\" }, { set = \"dk\", value = \"$other\" }, { set = \"dk\", value = \"$$\" }]",
    );
    let s = cfg.states();
    let (flag, dk, other) = (
        s.find("flag").unwrap(),
        s.find("dk").unwrap(),
        s.find("other").unwrap(),
    );
    let combo: InputCombo = "A".parse().unwrap();
    assert_eq!(
        cfg.keymaps()[0].get(&combo).unwrap(),
        &Action::Sequence(vec![
            Action::Set {
                var: flag,
                value: SetValue::Literal(StateValue::Bool(false))
            },
            Action::Set {
                var: dk,
                value: SetValue::Literal(StateValue::Str("´".into()))
            },
            Action::Set {
                var: dk,
                value: SetValue::State(other)
            },
            Action::Set {
                var: dk,
                value: SetValue::Literal(StateValue::Str("$".into()))
            },
        ])
    );
}

#[test]
fn latch_branches() {
    let cfg = entry_config(
        "{ latch = \"flag\", on = [\"F2\", { set = \"flag\", value = false }], off = \"pass\", then = \"keep\" }",
    );
    let flag = cfg.states().find("flag").unwrap();
    let combo: InputCombo = "A".parse().unwrap();
    let Action::Latch { var, on, off, then } = cfg.keymaps()[0].get(&combo).unwrap() else {
        panic!("not a latch");
    };
    assert_eq!(*var, flag);
    assert_eq!(**off, Action::Pass, "a branch may pass");
    assert_eq!(*then, LatchThen::Keep);
    assert!(matches!(**on, Action::Sequence(ref s) if s.len() == 2));
    assert!(matches!(
        entry(
            "{ latch = \"flag\", on = \"ignore\", off = { bind = \"Alt-Grave\" }, then = \"toggle\" }"
        ),
        Action::Latch {
            then: LatchThen::Toggle,
            ..
        }
    ));
}

#[test]
fn multitap_counts_taps() {
    assert_eq!(
        entry("{ multitap = [\"A\", [\"B\", \"C\"], \"ignore\"] }"),
        Action::Multitap(vec![
            chord("A"),
            Action::Sequence(vec![chord("B"), chord("C")]),
            Action::Ignore
        ])
    );
}

#[test]
fn exec_and_builtins() {
    assert_eq!(
        entry("{ exec = [\"gnome-terminal\", \"--\", \"\"] }"),
        Action::Exec(vec!["gnome-terminal".into(), "--".into(), String::new()])
    );
    for b in Builtin::ALL {
        assert_eq!(
            entry(&format!("{{ builtin = \"{}\" }}", b.name())),
            Action::Builtin(*b)
        );
    }
}
