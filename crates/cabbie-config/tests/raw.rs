//! Raw modifier keys (inventory gap G3): the `{ raw = KEY }` modmap target
//! and the `Raw…` tokens on the left side of a keymap entry.

mod common;

use cabbie_config::{InputCombo, Key, ModTarget, ModmapKind, Mods, Multipurpose, OutputMod};
use common::*;

fn combo(s: &str) -> InputCombo {
    s.parse().unwrap_or_else(|e| panic!("{s:?} rejected: {e}"))
}

fn modmap(map: &str) -> String {
    format!("[[modmap]]\nname = \"m\"\n[modmap.map]\n{map}\n")
}

fn multipurpose(map: &str) -> String {
    format!("[[multipurpose]]\nname = \"m\"\n[multipurpose.map]\n{map}\n")
}

#[test]
fn every_modifier_key_is_a_raw_target_in_plain_and_multipurpose_maps() {
    for &key in &ModTarget::RAW_KEYS {
        let name = key.name();
        let cfg = load(&[(
            "modmaps/a.toml",
            &modmap(&format!("TAB = {{ raw = \"{name}\" }}")),
        )]);
        let ModmapKind::Plain(map) = cfg.modmaps()[0].kind() else {
            panic!("plain")
        };
        assert_eq!(map[&Key::TAB], ModTarget::Raw(key), "{name}");

        let lower = name.to_ascii_lowercase();
        let file = multipurpose(&format!(
            "CAPSLOCK = {{ tap = \"ESC\", hold = {{ raw = \"{lower}\" }} }}"
        ));
        let cfg = load(&[("modmaps/a.toml", &file)]);
        let ModmapKind::Multipurpose(map) = cfg.modmaps()[0].kind() else {
            panic!("multipurpose")
        };
        assert_eq!(
            map[&Key::CAPSLOCK],
            Multipurpose {
                tap: Key::ESC,
                hold: ModTarget::Raw(key)
            }
        );
    }
}

#[test]
fn raw_target_errors_are_located() {
    let file = modmap(
        "A = { raw = \"B\" }\nB = { raw = \"Nope\" }\nC = { raw = 5 }\nD = { raw = \"LEFTCTRL\", side = 1 }\nE = {}\nF = { raw = \"KEY_LEFTCTRL\" }",
    );
    assert_eq!(
        errors(&[("modmaps/a.toml", &file)]),
        [
            "modmaps/a.toml:4:13: `raw` keeps a modifier key out of the role system, and `B` is not a modifier key; map it to `\"B\"` instead",
            "modmaps/a.toml:5:13: unknown key `Nope`",
            "modmaps/a.toml:6:13: expected a string, found an integer",
            "modmaps/a.toml:7:25: unknown key `side` in a raw target; expected raw",
            "modmaps/a.toml:8:5: a target table needs `raw`",
            "modmaps/a.toml:9:13: unknown key `KEY_LEFTCTRL`; write key names without `KEY_`, as `LEFTCTRL`",
        ]
    );
}

#[test]
fn a_multipurpose_tap_cannot_be_raw() {
    let file = multipurpose("CAPSLOCK = { tap = { raw = \"LEFTCTRL\" }, hold = \"Cmd\" }");
    assert_eq!(
        errors(&[("modmaps/a.toml", &file)]),
        ["modmaps/a.toml:4:20: expected a string, found a table"]
    );
}

#[test]
fn raw_tokens_parse_in_any_case_and_display_canonically() {
    let c = combo("rawctrl-g");
    assert_eq!(c.raw, Mods::EMPTY.with(OutputMod::Ctrl));
    assert!(c.roles.is_empty());
    assert_eq!(c.to_string(), "RawCtrl-G");
    let c = combo("RawSuper-Ctrl-RawShift-Cmd-RawAlt-G");
    assert_eq!(c.roles.len(), 2);
    assert_eq!(c.raw.len(), 3);
    assert_eq!(c.to_string(), "Cmd-Ctrl-RawAlt-RawShift-RawSuper-G");
    assert_eq!(combo(&c.to_string()), c);
    assert_eq!(InputCombo::bare(Key::ENTER), combo("Enter"));
    for name in ["RawCtrl", "RawAlt", "RawShift", "RawSuper"] {
        assert_eq!(combo(&format!("{name}-A")).raw.len(), 1, "{name}");
    }
    assert_eq!(
        cabbie_config::chord::raw_mod("RAWALT"),
        Some(OutputMod::Alt)
    );
    assert_eq!(cabbie_config::chord::raw_mod("RawAltGr"), None);
    assert_eq!(cabbie_config::chord::raw_mod("Ra"), None);
    assert_eq!(cabbie_config::chord::raw_mod("Ctrl"), None);
}

#[test]
fn raw_token_errors() {
    let cases = [
        (
            "RawAltGr-A",
            0,
            "unknown raw modifier `RawAltGr`; expected one of: RawCtrl, RawAlt, RawShift, RawSuper",
        ),
        (
            "Cmd-RawHyper-A",
            4,
            "unknown raw modifier `RawHyper`; expected one of: RawCtrl, RawAlt, RawShift, RawSuper",
        ),
        ("RawCtrl-rawctrl-A", 8, "`rawctrl` appears twice"),
        (
            "Cmd-RawCtrl",
            4,
            "`RawCtrl` is a modifier; a chord must end with a key name",
        ),
    ];
    for (text, offset, reason) in cases {
        let e = text.parse::<InputCombo>().expect_err(text);
        assert_eq!(
            (e.offset, e.to_string().as_str()),
            (offset, reason),
            "{text}"
        );
    }
    let e = "RawCtrl-A"
        .parse::<cabbie_config::OutputChord>()
        .expect_err("output side");
    assert_eq!(e.offset, 0);
    assert_eq!(
        e.to_string(),
        "`RawCtrl` is a raw input key; the right side uses output modifiers (Ctrl, Alt, Shift, Super, AltGr)"
    );
    let e = "Alt-A"
        .parse::<InputCombo>()
        .expect_err("output mod on input");
    assert_eq!(
        e.to_string(),
        "`Alt` is an output modifier; the left side uses roles (Cmd, Option, Ctrl, Shift, Fn, LCmd, LOption, LCtrl, LShift, RCmd, ROption, RCtrl, RShift) or raw keys (RawCtrl, RawAlt, RawShift, RawSuper)"
    );
}

#[test]
fn raw_rows_are_their_own_combos_in_a_keymap() {
    let cfg = load(&[(
        "keymaps/t.toml",
        "[[keymap]]\nname = \"t\"\n[keymap.map]\n\"Cmd-G\" = \"F3\"\n\"RawCtrl-G\" = \"F3\"\n\"Ctrl-RawCtrl-G\" = \"Alt-F3\"\n",
    )]);
    let k = &cfg.keymaps()[0];
    assert_eq!(k.len(), 3);
    assert!(k.get(&combo("RawCtrl-G")).is_some());
    assert!(k.get(&combo("Ctrl-RawCtrl-G")).is_some());
    assert!(k.get(&combo("Ctrl-G")).is_none());
    assert!(k.get(&combo("RawAlt-G")).is_none());
}

#[test]
fn a_raw_row_written_twice_is_a_duplicate() {
    assert_eq!(
        errors(&[(
            "keymaps/t.toml",
            "[[keymap]]\nname = \"t\"\n[keymap.map]\n\"RawCtrl-G\" = \"F3\"\n\"rawCTRL-g\" = \"F4\"\n",
        )]),
        ["keymaps/t.toml:5:1: `rawCTRL-g` is the same combo as `RawCtrl-G` on line 4"]
    );
}

#[test]
fn modifier_and_role_sets_default_to_empty() {
    assert_eq!(Mods::default(), Mods::EMPTY);
    assert_eq!(cabbie_config::Roles::default(), cabbie_config::Roles::EMPTY);
    assert_eq!(InputCombo::bare(Key::F15).raw, Mods::default());
}
