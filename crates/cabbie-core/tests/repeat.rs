//! Key repeat (keys.md, Key repeat): a single-chord action holds its
//! output key while the input key is held and drops input repeats;
//! sequences, macros and text fire once; a modifier change during a repeat
//! releases the held output and evaluates the key again as a fresh press.

mod common;

use common::*;

const APP: &str = "org.gnome.Calculator";

fn cfg() -> std::sync::Arc<cabbie_config::Config> {
    let rows = [
        "\"Cmd-J\" = \"Ctrl-Right\"",
        "\"Shift-Cmd-J\" = \"Ctrl-Shift-Right\"",
        "\"Cmd-K\" = [\"A\", \"B\"]",
        "\"Cmd-T\" = { text = \"hi\" }",
        "\"Cmd-L\" = \"launcher\"",
        "\"Cmd-M\" = { latch = \"flag\", on = \"F2\", off = \"F3\", then = \"toggle\" }",
    ]
    .join("\n");
    config_suspended(&[
        ("settings.toml", "[state.flag]\ndefault = true\n"),
        ("keymaps/t.toml", &keymap("t", "{}", &rows)),
    ])
}

fn rig() -> Rig {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP);
    rig
}

#[test]
fn a_chord_holds_its_output_and_drops_input_repeats() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "J");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL*", "+RIGHT*"]);
    rig.repeat(KBD, "J").repeat(KBD, "J");
    assert!(rig.take_ev().is_empty(), "the compositor repeats Right");
    assert_eq!(rig.down_now(), ["LEFTCTRL", "RIGHT"]);
    rig.up(KBD, "J");
    assert_eq!(rig.take_ev(), ["-RIGHT*", "-LEFTCTRL*"]);
    rig.up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty());
    rig.assert_nothing_down();
}

#[test]
fn a_sequence_fires_once_and_never_repeats() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "K");
    assert_eq!(rig.take_ev(), ["+A*", "-A*", "+B*", "-B*"]);
    rig.repeat(KBD, "K").repeat(KBD, "K").up(KBD, "K");
    assert!(rig.take_ev().is_empty());
    rig.up(KBD, "LEFTMETA");
    rig.assert_nothing_down();
}

#[test]
fn text_fires_once_and_never_repeats() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "T");
    assert_eq!(rig.take_ev(), ["+H*", "-H*", "+I*", "-I*"]);
    rig.repeat(KBD, "T").up(KBD, "T").up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty());
}

#[test]
fn a_launcher_chord_is_held_like_a_chord() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "L").repeat(KBD, "L");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL*", "+LEFTSHIFT*", "+SPACE*"]);
    rig.up(KBD, "L");
    assert_eq!(rig.take_ev(), ["-SPACE*", "-LEFTCTRL*", "-LEFTSHIFT*"]);
}

#[test]
fn a_latch_fires_once() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "M").repeat(KBD, "M");
    assert_eq!(rig.take_ev(), ["+F2*", "-F2*"]);
    rig.up(KBD, "M");
    assert!(rig.take_ev().is_empty());
}

#[test]
fn defaults_keep_repeating_through() {
    let mut rig = rig();
    rig.down(KBD, "A").repeat(KBD, "A").up(KBD, "A");
    assert_eq!(rig.take_ev(), ["+A", "=A", "-A"]);
}

#[test]
fn a_modifier_pressed_during_a_repeat_starts_a_fresh_press() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA")
        .down(KBD, "J")
        .repeat(KBD, "J")
        .take_ev();
    rig.down(KBD, "LEFTSHIFT");
    assert_eq!(
        rig.take_ev(),
        [
            "-RIGHT*",
            "-LEFTCTRL*",
            "+LEFTCTRL*",
            "+LEFTSHIFT*",
            "+RIGHT*"
        ]
    );
    rig.repeat(KBD, "J");
    assert!(rig.take_ev().is_empty(), "the new chord is held");
    rig.up(KBD, "J").up(KBD, "LEFTSHIFT").up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-RIGHT*", "-LEFTCTRL*", "-LEFTSHIFT*"]);
    rig.assert_nothing_down();
}

#[test]
fn a_modifier_released_during_a_repeat_starts_a_fresh_press() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA")
        .down(KBD, "J")
        .repeat(KBD, "J")
        .take_ev();
    rig.up(KBD, "LEFTMETA");
    // J alone goes out through the defaults and repeats from now on.
    assert_eq!(rig.take_ev(), ["-RIGHT*", "-LEFTCTRL*", "+J"]);
    rig.repeat(KBD, "J").up(KBD, "J");
    assert_eq!(rig.take_ev(), ["=J", "-J"]);
    rig.assert_nothing_down();
}

#[test]
fn a_modifier_change_before_any_repeat_only_releases_the_chord() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "J").take_ev();
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-RIGHT*", "-LEFTCTRL*"]);
    rig.repeat(KBD, "J").up(KBD, "J");
    assert!(rig.take_ev().is_empty(), "the key was consumed");
    rig.assert_nothing_down();
}

#[test]
fn a_raw_modifier_change_also_counts() {
    let raw = "[[modmap]]\nname = \"r\"\n[modmap.map]\nRIGHTCTRL = { raw = \"RIGHTCTRL\" }\n";
    let rows = "\"Cmd-J\" = \"Ctrl-Right\"";
    let cfg = config_suspended(&[
        ("modmaps/r.toml", raw),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "J")
        .take_ev();
    rig.down(KBD, "RIGHTCTRL");
    assert_eq!(rig.take_ev(), ["+RIGHTCTRL", "-RIGHT*", "-LEFTCTRL*"]);
    rig.up(KBD, "RIGHTCTRL").up(KBD, "J").up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-RIGHTCTRL"]);
    rig.assert_nothing_down();
}

#[test]
fn another_key_ends_the_held_chord() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "J").take_ev();
    rig.down(KBD, "K");
    assert_eq!(
        rig.take_ev(),
        ["-RIGHT*", "-LEFTCTRL*", "+A*", "-A*", "+B*", "-B*"]
    );
    rig.up(KBD, "J").up(KBD, "K").up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty());
    rig.assert_nothing_down();
}

#[test]
fn a_chord_whose_key_is_already_down_lifts_it_first() {
    let rows = "\"Cmd-J\" = \"A\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let mut rig = Rig::new(&cfg);
    rig.engine.add_device(
        KBD2,
        cabbie_core::DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    rig.focus(APP)
        .down(KBD2, "A")
        .down(KBD, "LEFTMETA")
        .down(KBD, "J");
    assert_eq!(rig.take_ev(), ["+A", "-A*", "+A*"]);
    rig.up(KBD, "J").up(KBD2, "A").up(KBD, "LEFTMETA");
    rig.assert_nothing_down();
}
