//! Where keymap and modmap file errors point.

mod common;

use common::*;

const KEYMAP: &str = r#"bogus = 1
[[keymap]]
when = { app = "x" }
[keymap.map]
"Ctrl-Cmd-A" = "A"
"Cmd-Ctrl-A" = "B"
"Cmd-LCmd-B" = "C"
"Cmd-Nope" = "D"
E = "Bogus"

[[keymap]]
name = "  "
frob = true
when = { kbtype = "nope" }
map = 5

[[keymap]]
name = 7
"#;

const MODMAP: &str = r#"[[multipurpose]]
name = "mp"
[multipurpose.map]
CAPSLOCK = { tap = "Cmd", hold = "LCtrl" }
ENTER = { tap = "Nope", hold = "Nope2" }
TAB = { hold = "Cmd", extra = 1 }
ESC = "Cmd"

[[modmap]]
name = "plain"
[modmap.map]
capslock = "LCmd"
KEY_A = "B"
LEFTALT = "Cmd"
leftalt = "RCmd"
RIGHTALT = 3
F13 = "ROpt"
"#;

#[test]
fn every_keymap_error_is_located() {
    assert_eq!(
        errors(&[("keymaps/bad.toml", KEYMAP)]),
        [
            r#"keymaps/bad.toml:1:1: unknown key `bogus` in a keymap file (it holds [[keymap]] tables); expected keymap"#,
            r#"keymaps/bad.toml:2:1: a keymap needs a `name`"#,
            r#"keymaps/bad.toml:6:1: `Cmd-Ctrl-A` is the same combo as `Ctrl-Cmd-A` on line 5"#,
            r#"keymaps/bad.toml:7:6: `Cmd` and `LCmd` are both Cmd; a combo names one of Cmd, LCmd or RCmd"#,
            r#"keymaps/bad.toml:8:6: unknown key `Nope`"#,
            r#"keymaps/bad.toml:9:6: unknown key `Bogus`"#,
            r#"keymaps/bad.toml:12:8: a keymap name cannot be empty"#,
            r#"keymaps/bad.toml:13:1: unknown key `frob` in a keymap; expected name, when, map"#,
            r#"keymaps/bad.toml:14:19: unknown kbtype `nope`; expected one of: apple, windows, ibm, chromebook"#,
            r#"keymaps/bad.toml:15:7: expected a table, found an integer"#,
            r#"keymaps/bad.toml:18:8: expected a string, found an integer"#,
        ]
    );
}

#[test]
fn every_modmap_error_is_located() {
    assert_eq!(
        errors(&[("modmaps/bad.toml", MODMAP)]),
        [
            r#"modmaps/bad.toml:4:20: `Cmd` is a role; `tap` must be a key"#,
            r#"modmaps/bad.toml:4:34: `LCtrl` only works on the left side of a keymap entry; a modmap target uses `Ctrl`"#,
            r#"modmaps/bad.toml:5:17: unknown key `Nope`"#,
            r#"modmaps/bad.toml:5:32: unknown key or role `Nope2`"#,
            r#"modmaps/bad.toml:6:7: a multipurpose entry needs `tap`"#,
            r#"modmaps/bad.toml:6:23: unknown key `extra` in a multipurpose entry; expected tap, hold"#,
            r#"modmaps/bad.toml:7:7: expected a table, found a string"#,
            r#"modmaps/bad.toml:12:12: `LCmd` only works on the left side of a keymap entry; a modmap target uses `Cmd`"#,
            r#"modmaps/bad.toml:13:1: unknown key `KEY_A`; write key names without `KEY_`, as `A`"#,
            r#"modmaps/bad.toml:15:1: `leftalt` is the same key as `LEFTALT` on line 14"#,
            r#"modmaps/bad.toml:16:12: expected a string, found an integer"#,
            r#"modmaps/bad.toml:17:7: unknown key or role `ROpt`"#,
        ]
    );
}

#[test]
fn file_shapes() {
    assert_eq!(
        errors(&[
            ("keymaps/a.toml", "keymap = 1\n"),
            (
                "modmaps/b.toml",
                "modmap = [1]\nmultipurpose = {}\nkeymap = []\n"
            )
        ]),
        [
            "modmaps/b.toml:1:11: expected a table, found an integer",
            "modmaps/b.toml:2:16: `multipurpose` must be [[multipurpose]] tables",
            "modmaps/b.toml:3:1: unknown key `keymap` in a modmap file (it holds [[modmap]] and [[multipurpose]] tables); expected modmap, multipurpose",
            "keymaps/a.toml:1:10: `keymap` must be [[keymap]] tables",
        ]
    );
}

#[test]
fn syntax_errors_stop_semantic_checks() {
    let found = errors(&[(
        "keymaps/a.toml",
        "[[keymap]]\nname = \"x\"\n[keymap.map]\n\"Cmd-Nope\" = \n",
    )]);
    assert!(!found.is_empty());
    assert!(
        found
            .iter()
            .all(|e| e.starts_with("keymaps/a.toml:4:") && e.contains("invalid TOML: ")),
        "{found:?}"
    );
}

#[test]
fn a_multipurpose_entry_needs_hold() {
    assert_error(
        &[(
            "modmaps/m.toml",
            "[[multipurpose]]\nname = \"m\"\n[multipurpose.map]\nTAB = { tap = \"TAB\" }\n",
        )],
        "modmaps/m.toml:4:7: a multipurpose entry needs `hold`",
    );
}
