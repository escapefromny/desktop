//! Ordered keymap lookup: first matching keymap with an entry wins, role
//! defaults otherwise, `pass` stops lower keymaps, sided rows (G1), the
//! `multi_lang` own roles. Raw rows (G3) are in `raw_rows.rs`.

mod common;

use cabbie_config::{Setting, SettingValue};
use common::*;

const APP: &str = "org.gnome.Calculator";

#[test]
fn the_first_keymap_with_an_entry_decides() {
    let cfg = config(&[
        (
            "keymaps/10-a.toml",
            &keymap("A", "{ app = \"nope\" }", "\"Cmd-R\" = \"F1\""),
        ),
        (
            "keymaps/20-b.toml",
            &keymap("B", "{}", "\"Cmd-T\" = \"F2\""),
        ),
        (
            "keymaps/30-c.toml",
            &keymap("C", "{}", "\"Cmd-R\" = \"F3\"\n\"Cmd-T\" = \"F4\""),
        ),
    ]);
    let r = probe(&cfg, APP, &["Cmd-R", "Cmd-T", "Cmd-Y"]);
    assert_eq!(outputs(&r), [vec!["F3"], vec!["F2"], vec!["Ctrl-Y"]]);
    let shown = r.to_string();
    assert!(
        shown.contains("  keymap: keymaps/30-c.toml:1:1 \"C\": \"Cmd-R\" = \"F3\"\n"),
        "{shown}"
    );
    assert!(shown.contains("  defaults: Cmd-Y\n"), "{shown}");
}

#[test]
fn unmapped_combos_go_out_through_role_defaults() {
    let cfg = config(&[("groups.toml", GROUPS)]);
    assert_eq!(out1(&cfg, APP, "Cmd-R"), ["Ctrl-R"]);
    assert_eq!(out1(&cfg, APP, "Shift-Cmd-R"), ["Ctrl-Shift-R"]);
    assert_eq!(out1(&cfg, APP, "Ctrl-Option-Cmd-R"), ["Ctrl-Alt-Super-R"]);
    assert_eq!(out1(&cfg, "kitty", "Ctrl-R"), ["Ctrl-R"]);
    assert_eq!(out1(&cfg, APP, "Ctrl-R"), ["Super-R"]);
    assert_eq!(out1(&cfg, APP, "ROption-E"), ["AltGr-E"]);
    assert_eq!(out1(&cfg, APP, "R"), ["R"]);
}

#[test]
fn pass_emits_role_defaults_and_stops_lower_keymaps() {
    let cfg = config(&[
        (
            "keymaps/10.toml",
            &keymap("Shadow", "{}", "\"Cmd-C\" = \"pass\"\nEnter = \"pass\""),
        ),
        (
            "keymaps/20.toml",
            &keymap("Low", "{}", "\"Cmd-C\" = \"Ctrl-Insert\"\nEnter = \"F2\""),
        ),
    ]);
    let r = probe(&cfg, APP, &["Cmd-C", "Enter"]);
    assert_eq!(outputs(&r), [vec!["Ctrl-C"], vec!["ENTER"]]);
    assert_eq!(
        r.steps[0].events,
        ["+LEFTCTRL", "+C", "-C", "-LEFTCTRL"],
        "passthrough, not paced"
    );
}

#[test]
fn ignore_swallows_the_combo_and_its_modifier() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Option-Tab\" = \"ignore\""),
    )]);
    let r = probe(&cfg, APP, &["Option-Tab", "keys:LEFTALT+TAB"]);
    assert_eq!(outputs(&r), [Vec::<String>::new(), vec![]]);
    assert!(r.steps[1].events.is_empty());
}

#[test]
fn a_remapped_combo_never_leaks_its_input_modifier() {
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Option-Left\" = \"Ctrl-Left\""),
    )]);
    let r = probe(&cfg, APP, &["keys:LEFTALT+LEFT"]);
    assert_eq!(
        r.steps[0].events,
        ["+LEFTCTRL*", "+LEFT*", "-LEFT*", "-LEFTCTRL*"]
    );
}

#[test]
fn a_mapped_combo_after_an_unmapped_one_lifts_and_restores_the_default() {
    let cfg = config(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-Left\" = \"Home\""),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .tap("C")
        .tap("LEFT")
        .tap("V")
        .up(KBD, "LEFTMETA");
    assert_eq!(rig.take(), ["Ctrl-C", "HOME", "Ctrl-V"]);
    rig.assert_nothing_down();
}

#[test]
fn left_only_and_right_only_rows() {
    let rows = "\"LOption-E\" = \"F1\"\n\"ROption-U\" = \"F2\"\n\"Option-I\" = \"F3\"\n\"LCmd-K\" = \"F4\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe(
        &cfg,
        APP,
        &[
            "keys:LEFTALT+E",
            "keys:RIGHTALT+E",
            "keys:RIGHTALT+U",
            "keys:LEFTALT+U",
            "keys:LEFTALT+I",
            "keys:RIGHTALT+I",
            "keys:LEFTMETA+K",
            "keys:RIGHTMETA+K",
        ],
    );
    assert_eq!(
        outputs(&r),
        [
            vec!["F1"],
            vec!["AltGr-E"],
            vec!["F2"],
            vec!["Alt-U"],
            vec!["F3"],
            vec!["F3"],
            vec!["F4"],
            vec!["Ctrl-K"],
        ]
    );
}

#[test]
fn a_sided_row_beats_an_either_side_row_in_the_same_keymap() {
    let rows = "\"Cmd-A\" = \"F1\"\n\"RCmd-A\" = \"F2\"\n\"LCmd-B\" = \"F3\"\n\"Cmd-B\" = \"F4\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe(
        &cfg,
        APP,
        &[
            "keys:LEFTMETA+A",
            "keys:RIGHTMETA+A",
            "keys:LEFTMETA+B",
            "keys:RIGHTMETA+B",
        ],
    );
    assert_eq!(outputs(&r), [["F1"], ["F2"], ["F3"], ["F4"]]);
}

#[test]
fn across_keymaps_an_earlier_either_side_row_wins() {
    let cfg = config_suspended(&[
        (
            "keymaps/10.toml",
            &keymap("first", "{}", "\"Option-E\" = \"F1\""),
        ),
        (
            "keymaps/20.toml",
            &keymap("second", "{}", "\"ROption-E\" = \"F2\""),
        ),
    ]);
    assert_eq!(out1(&cfg, APP, "keys:RIGHTALT+E"), ["F1"]);
}

#[test]
fn both_keys_of_a_pair_held_match_only_the_either_side_row() {
    let rows = "\"Cmd-A\" = \"F1\"\n\"LCmd-B\" = \"F2\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let r = probe(
        &cfg,
        APP,
        &["keys:LEFTMETA+RIGHTMETA+A", "keys:LEFTMETA+RIGHTMETA+B"],
    );
    assert_eq!(outputs(&r), [vec!["F1"], vec!["Ctrl-B"]]);
}

#[test]
fn multi_lang_makes_right_option_and_right_cmd_their_own_roles() {
    let rows =
        "\"Option-E\" = \"F1\"\n\"Cmd-C\" = \"F2\"\n\"RCmd-V\" = \"F3\"\n\"Ctrl-K\" = \"F4\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let steps = [
        "keys:RIGHTALT+E",
        "keys:RIGHTMETA+C",
        "keys:RIGHTMETA+V",
        "keys:RIGHTCTRL+K",
    ];
    let off = probe(&cfg, APP, &steps);
    assert_eq!(outputs(&off), [["F1"], ["F2"], ["F3"], ["F4"]]);
    let on = probe_with(&cfg, APP, &steps, |s| {
        s.settings
            .push((Setting::MultiLang, SettingValue::Bool(true)));
    });
    assert_eq!(outputs(&on), [["AltGr-E"], ["Ctrl-C"], ["F3"], ["F4"]]);
    // A combo written with ROption is held as the own role too.
    assert_eq!(
        outputs(&probe_with(&cfg, APP, &["ROption-E"], |s| {
            s.settings
                .push((Setting::MultiLang, SettingValue::Bool(true)));
        })),
        [["AltGr-E"]]
    );
}

#[test]
fn a_role_lifted_for_a_remap_is_not_put_back_as_a_lone_tap() {
    // Regression: the resumed Cmd's Ctrl used to be pressed again after
    // the Home and released with the Cmd, which reads as a Ctrl tap
    // (GNOME's locate-pointer).
    let cfg = config_suspended(&[(
        "keymaps/t.toml",
        &keymap("t", "{}", "\"Cmd-Left\" = \"Home\""),
    )]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA").tap("C").tap("LEFT");
    rig.down(KBD, "LEFTSHIFT")
        .up(KBD, "LEFTSHIFT")
        .up(KBD, "LEFTMETA");
    assert_eq!(rig.take(), ["Ctrl-C", "HOME", "LEFTSHIFT"]);
    rig.assert_nothing_down();
}
