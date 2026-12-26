//! Raw rows (gap G3): `RawCtrl`-style tokens match modifier keys that
//! have no role, whether a modmap made them raw, the keyboard type gives
//! them no role, or the context is remote.

mod common;

use cabbie_core::probe::Keyboard;
use common::*;

const APP: &str = "org.gnome.Calculator";

#[test]
fn raw_rows_fire_only_for_raw_keys_and_role_rows_never_do() {
    let modmap =
        "[[modmap]]\nname = \"raw caps\"\n[modmap.map]\nCAPSLOCK = { raw = \"LEFTCTRL\" }\n";
    let rows = "\"Cmd-G\" = \"F3\"\n\"RawCtrl-G\" = \"F3\"\n\"Ctrl-RawCtrl-G\" = \"Alt-F3\"\n\"Ctrl-H\" = \"F9\"";
    let cfg = config_suspended(&[
        ("modmaps/m.toml", modmap),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let r = probe(
        &cfg,
        APP,
        &[
            "keys:LEFTMETA+G",
            "keys:CAPSLOCK+G",
            "keys:CAPSLOCK+LEFTCTRL+G",
            "keys:CAPSLOCK+H",
            "keys:CAPSLOCK+J",
            "RawCtrl-G",
        ],
    );
    assert_eq!(
        outputs(&r),
        [
            vec!["F3"],
            vec!["LEFTCTRL", "F3"],
            vec!["LEFTCTRL", "Alt-F3"],
            vec!["Ctrl-H"],
            vec!["Ctrl-J"],
            vec!["LEFTCTRL", "F3"],
        ]
    );
    // Only role keys are suspended (keys.md, Modifier suspend): the raw
    // Ctrl goes out at once as itself and the remap lifts it, which reads
    // as a lone Ctrl tap before the F3. It is not put back.
    assert_eq!(
        r.steps[1].events,
        ["+LEFTCTRL", "-LEFTCTRL*", "+F3*", "-F3*"]
    );
}

#[test]
fn a_modifier_key_with_no_role_is_raw() {
    let rows = "\"RawSuper-L\" = \"F5\"\n\"Cmd-L\" = \"F6\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe_with(&cfg, APP, &["keys:LEFTMETA+L", "keys:LEFTALT+L"], |s| {
        s.keyboard = Keyboard::Type(cabbie_config::KbType::Ibm);
    });
    // The raw Super is down on the output, lifted for the F5.
    assert_eq!(outputs(&r), [vec!["LEFTMETA", "F5"], vec!["F6"]]);
}

#[test]
fn remote_has_no_roles_but_raw_and_bare_rows_still_match() {
    let rows = "\"Cmd-C\" = \"F1\"\n\"RawSuper-C\" = \"F2\"\nF14 = \"F3\"";
    let cfg = config_suspended(&[
        ("groups.toml", GROUPS),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let r = probe(
        &cfg,
        "remmina",
        &["keys:LEFTMETA+C", "keys:LEFTALT+C", "keys:F14"],
    );
    assert_eq!(
        outputs(&r),
        [vec!["LEFTMETA", "F2"], vec!["Alt-C"], vec!["F3"]]
    );
}
