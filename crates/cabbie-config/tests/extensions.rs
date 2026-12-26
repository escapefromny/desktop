//! The `notify` action (inventory gap G6), the `type_context` and
//! `log_context` builtins (G7, G8), and writing actions back in config
//! syntax.

mod common;

use cabbie_config::{Action, Builtin, Config, InputCombo};
use common::*;

const STATES: &str = "[state.flag]\ndefault = true\n[state.dk]\ndefault = \"\"\n";

fn entry_config(action: &str) -> Config {
    let keymap = format!("[[keymap]]\nname = \"t\"\n[keymap.map]\nA = {action}\n");
    load(&[("settings.toml", STATES), ("keymaps/t.toml", &keymap)])
}

fn entry(action: &str) -> Action {
    let combo: InputCombo = "A".parse().unwrap();
    entry_config(action).keymaps()[0]
        .get(&combo)
        .unwrap()
        .clone()
}

fn entry_error(action: &str) -> Vec<String> {
    let keymap = format!("[[keymap]]\nname = \"t\"\n[keymap.map]\nA = {action}\n");
    errors(&[("settings.toml", STATES), ("keymaps/t.toml", &keymap)])
}

#[test]
fn notify_works_alone_in_a_sequence_and_in_branches() {
    assert_eq!(
        entry("{ notify = \"needs a font\" }"),
        Action::Notify("needs a font".into())
    );
    assert_eq!(
        entry("[{ unicode = \"\u{F8FF}\" }, { notify = \"two\\nlines\" }]"),
        Action::Sequence(vec![
            Action::Unicode(cabbie_config::TextValue::Literal("\u{F8FF}".into())),
            Action::Notify("two\nlines".into()),
        ])
    );
    let latch =
        entry("{ latch = \"flag\", on = { notify = \"on\" }, off = \"B\", then = \"keep\" }");
    assert!(matches!(latch, Action::Latch { on, .. } if *on == Action::Notify("on".into())));
    let tap = entry("{ multitap = [\"B\", { notify = \"two\" }] }");
    assert!(matches!(tap, Action::Multitap(v) if v[1] == Action::Notify("two".into())));
}

#[test]
fn notify_errors_are_located() {
    assert_eq!(
        entry_error("{ notify = \"  \" }"),
        ["keymaps/t.toml:4:16: `notify` needs something to show"]
    );
    assert_eq!(
        entry_error("{ notify = \"\" }"),
        ["keymaps/t.toml:4:16: `notify` needs something to show"]
    );
    assert_eq!(
        entry_error("{ notify = \"ab\\u0007\" }"),
        ["keymaps/t.toml:4:16: `notify` cannot show the control character '\\u{7}'"]
    );
    assert_eq!(
        entry_error("{ notify = 'a\tb' }"),
        ["keymaps/t.toml:4:18: `notify` cannot show the control character '\\t'"]
    );
    assert_eq!(
        entry_error("{ notify = 5 }"),
        ["keymaps/t.toml:4:16: expected a string, found an integer"]
    );
    assert_eq!(
        entry_error("{ notify = \"x\", text = \"y\" }"),
        ["keymaps/t.toml:4:5: an action table has one action, not text and notify"]
    );
}

#[test]
fn the_context_builtins_parse() {
    assert_eq!(
        entry("{ builtin = \"type_context\" }"),
        Action::Builtin(Builtin::TypeContext)
    );
    assert_eq!(
        entry("{ builtin = \"log_context\" }"),
        Action::Builtin(Builtin::LogContext)
    );
    assert_eq!(Builtin::ALL.len(), 7);
    assert_eq!(
        entry_error("{ builtin = \"Type_Context\" }"),
        [
            "keymaps/t.toml:4:17: unknown builtin `Type_Context`; expected one of: toggle_enabled, toggle_forced_numpad, toggle_capslock_notify, toggle_numlock_notify, diagnostics, type_context, log_context"
        ]
    );
}

/// Every form written back parses to the same action, and reads as the
/// canonical text.
#[test]
fn show_writes_canonical_config_syntax_that_round_trips() {
    let cases = [
        ("\"ctrl-shift-t\"", "\"Ctrl-Shift-T\""),
        (
            "[\"Home\", { sleep_ms = 20 }, \"Shift-End\"]",
            "[\"HOME\", { sleep_ms = 20 }, \"Shift-END\"]",
        ),
        ("{ bind = \"Alt-Tab\" }", "{ bind = \"Alt-TAB\" }"),
        (
            "{ text = \"a \\\"q\\\" \\\\ $$x\\n\" }",
            "{ text = \"a \\\"q\\\" \\\\ $$x\\n\" }",
        ),
        ("{ unicode = \"é€\" }", "{ unicode = \"é€\" }"),
        ("{ unicode = \"$dk\" }", "{ unicode = \"$dk\" }"),
        ("{ text = \"$5\" }", "{ text = \"$$5\" }"),
        ("\"ignore\"", "\"ignore\""),
        ("\"pass\"", "\"pass\""),
        ("\"launcher\"", "\"launcher\""),
        (
            "{ set = \"flag\", value = false }",
            "{ set = \"flag\", value = false }",
        ),
        (
            "{ set = \"dk\", value = \"´\" }",
            "{ set = \"dk\", value = \"´\" }",
        ),
        (
            "{ set = \"dk\", value = \"$$a\" }",
            "{ set = \"dk\", value = \"$$a\" }",
        ),
        (
            "{ set = \"dk\", value = \"$dk\" }",
            "{ set = \"dk\", value = \"$dk\" }",
        ),
        (
            "{ latch = \"flag\", on = \"F2\", off = [\"Enter\"], then = \"toggle\" }",
            "{ latch = \"flag\", on = \"F2\", off = [\"ENTER\"], then = \"toggle\" }",
        ),
        (
            "{ multitap = [\"A\", { builtin = \"diagnostics\" }] }",
            "{ multitap = [\"A\", { builtin = \"diagnostics\" }] }",
        ),
        (
            "{ exec = [\"notify-send\", \"a\\\"b\"] }",
            "{ exec = [\"notify-send\", \"a\\\"b\"] }",
        ),
        ("{ notify = \"x\\ny\" }", "{ notify = \"x\\ny\" }"),
    ];
    for (written, canonical) in cases {
        let cfg = entry_config(written);
        let combo: InputCombo = "A".parse().unwrap();
        let action = cfg.keymaps()[0].get(&combo).unwrap();
        let shown = action.show(cfg.states()).to_string();
        assert_eq!(shown, canonical, "{written}");
        assert_eq!(&entry(&shown), action, "round trip of {written}");
    }
}
