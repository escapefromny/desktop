//! Key repeat for keys that went out through the role defaults (keys.md,
//! Key repeat): "If modifiers change during a repeat, the held output is
//! released and the new combo is evaluated as a fresh press." That holds
//! for a passed-through key as it does for a held chord.

mod common;

use common::*;

const APP: &str = "org.gnome.Calculator";

fn rig() -> Rig {
    let rows = "\"Cmd-Left\" = \"Home\"\n\"Cmd-P\" = \"pass\"";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig
}

#[test]
fn a_modifier_pressed_during_a_repeat_evaluates_the_key_again() {
    let mut rig = rig();
    rig.down(KBD, "LEFT").repeat(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["+LEFT", "=LEFT"]);
    rig.down(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFT", "+HOME*"], "Cmd-Left is Home");
    rig.repeat(KBD, "LEFT");
    assert!(rig.take_ev().is_empty(), "the compositor repeats Home");
    rig.up(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["-HOME*"]);
    rig.up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "Cmd was used, so no lone tap");
    rig.assert_nothing_down();
}

#[test]
fn an_unmapped_combo_goes_out_again_through_the_defaults() {
    let mut rig = rig();
    rig.down(KBD, "LEFT").repeat(KBD, "LEFT").take_ev();
    rig.down(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFT", "+LEFTSHIFT", "+LEFT"]);
    rig.repeat(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["=LEFT"]);
    rig.up(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFT", "-LEFTSHIFT", "+LEFT"]);
    rig.up(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["-LEFT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_passed_key_is_evaluated_again_too() {
    let mut rig = rig();
    rig.down(KBD, "LEFTMETA").down(KBD, "P").repeat(KBD, "P");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL", "+P", "=P"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-P", "-LEFTCTRL", "+P"], "plain P now");
    rig.up(KBD, "P");
    assert_eq!(rig.take_ev(), ["-P"]);
    rig.assert_nothing_down();
}

#[test]
fn a_modifier_change_before_any_repeat_leaves_the_key_alone() {
    let mut rig = rig();
    rig.down(KBD, "LEFT").down(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["+LEFT"], "not repeating, so not a repeat");
    rig.repeat(KBD, "LEFT").up(KBD, "LEFT").up(KBD, "LEFTMETA");
    // No key went down after Cmd, so its release is a lone tap.
    assert_eq!(rig.take_ev(), ["=LEFT", "-LEFT", "+LEFTCTRL", "-LEFTCTRL"]);
    rig.assert_nothing_down();
}

#[test]
fn only_the_last_key_pressed_is_repeating() {
    let mut rig = rig();
    rig.down(KBD, "LEFT").repeat(KBD, "LEFT").down(KBD, "A");
    assert_eq!(rig.take_ev(), ["+LEFT", "=LEFT", "+A"]);
    rig.down(KBD, "LEFTMETA");
    assert!(
        rig.take_ev().is_empty(),
        "A took over the repeat, and A has not repeated"
    );
    rig.up(KBD, "A").up(KBD, "LEFT").up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-A", "-LEFT", "+LEFTCTRL", "-LEFTCTRL"]);
    rig.assert_nothing_down();
}

#[test]
fn a_modifier_dropped_by_device_removal_does_not_evaluate_again() {
    let mut rig = rig();
    rig.engine.add_device(
        KBD2,
        cabbie_core::DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    rig.down(KBD2, "LEFTSHIFT")
        .down(KBD, "LEFT")
        .repeat(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["+LEFTSHIFT", "+LEFT", "=LEFT"]);
    rig.engine.remove_device(KBD2, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-LEFTSHIFT"], "Left stays down as it was");
    rig.repeat(KBD, "LEFT").up(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["=LEFT", "-LEFT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_key_from_an_unknown_device_is_left_alone() {
    let other = cabbie_core::DeviceId(9);
    let mut rig = rig();
    rig.down(other, "LEFT").repeat(other, "LEFT");
    assert_eq!(rig.take_ev(), ["+LEFT", "=LEFT"]);
    rig.down(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "Cmd suspended; Left untouched");
    rig.up(other, "LEFT").up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFT", "+LEFTCTRL", "-LEFTCTRL"]);
    rig.assert_nothing_down();
}

/// [`rig`] plus CapsLock tapping Esc and holding as Cmd, and Right Ctrl
/// tapping F5 and holding as Left Shift (a modifier key, not a role).
fn rig_with_caps() -> Rig {
    let rows = "\"Cmd-Left\" = \"Home\"\n\"Cmd-T\" = \"Ctrl-T\"";
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\nRIGHTCTRL = { tap = \"F5\", hold = \"LEFTSHIFT\" }\n";
    let cfg = config_suspended(&[
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
        ("modmaps/m.toml", mp),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig
}

#[test]
fn a_key_rolled_after_an_undecided_hold_does_not_evaluate_the_repeat_again() {
    // Left repeating, CapsLock (Cmd) undecided, then T: T's press resolves
    // CapsLock as Cmd and ends Left's repeat itself, so Left is not sent
    // again as Cmd-Left (Home). Cmd-T goes out as it would with no repeat.
    let mut rig = rig_with_caps();
    rig.down(KBD, "LEFT").repeat(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["+LEFT", "=LEFT"]);
    rig.down(KBD, "CAPSLOCK");
    assert!(rig.take_ev().is_empty(), "undecided");
    rig.down(KBD, "T");
    assert_eq!(rig.take(), ["Ctrl-T"], "no Home");
    assert_eq!(
        rig.down_now(),
        ["T", "LEFTCTRL", "LEFT"],
        "Left is down as it was, next to the held Ctrl-T"
    );
    rig.up(KBD, "T").up(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.up(KBD, "LEFT");
    assert_eq!(rig.take_ev(), ["-LEFT"]);
    rig.assert_nothing_down();
}

#[test]
fn the_same_roll_without_a_repeat_gives_the_same_output() {
    let mut rig = rig_with_caps();
    rig.down(KBD, "LEFT").down(KBD, "CAPSLOCK").down(KBD, "T");
    assert_eq!(rig.take(), ["LEFT", "Ctrl-T"]);
    rig.up(KBD, "T").up(KBD, "CAPSLOCK").up(KBD, "LEFT");
    rig.take_ev();
    rig.assert_nothing_down();
}

#[test]
fn an_undecided_hold_resolved_by_its_timeout_evaluates_the_repeat_again() {
    // No key ends the repeat here: Cmd arriving by timeout is a modifier
    // change during the repeat.
    let mut rig = rig_with_caps();
    rig.down(KBD, "LEFT")
        .repeat(KBD, "LEFT")
        .down(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.wait(1000);
    assert_eq!(rig.take_ev(), ["-LEFT", "+HOME*"]);
    rig.up(KBD, "LEFT").up(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.assert_nothing_down();
}

#[test]
fn a_modifier_rolled_after_an_undecided_hold_evaluates_the_repeat_with_both() {
    // Left repeating, CapsLock undecided, then Shift: the new modifier is a
    // modifier change during the repeat, seen with Cmd resolved too.
    let rows = "\"Shift-Cmd-Left\" = \"Shift-Home\"";
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\n";
    let cfg = config_suspended(&[
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
        ("modmaps/m.toml", mp),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig.down(KBD, "LEFT")
        .repeat(KBD, "LEFT")
        .down(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.down(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFT", "+LEFTSHIFT*", "+HOME*"]);
    rig.up(KBD, "LEFT").up(KBD, "LEFTSHIFT").up(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.assert_nothing_down();
}

#[test]
fn a_second_undecided_key_after_an_undecided_hold_evaluates_the_repeat_again() {
    // Left repeating, CapsLock undecided, then Right Ctrl (also undecided):
    // CapsLock resolves as Cmd and nothing ends the repeat, so Left is
    // evaluated again with Cmd.
    let mut rig = rig_with_caps();
    rig.down(KBD, "LEFT")
        .repeat(KBD, "LEFT")
        .down(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.down(KBD, "RIGHTCTRL");
    assert_eq!(rig.take_ev(), ["-LEFT", "+HOME*"]);
    rig.up(KBD, "RIGHTCTRL");
    rig.up(KBD, "LEFT").up(KBD, "CAPSLOCK");
    rig.take_ev();
    rig.assert_nothing_down();
}

#[test]
fn a_key_rolled_after_an_undecided_hold_ends_a_repeating_chord_without_a_new_combo() {
    // The held-chord form: Cmd-F (Right) repeating, CapsLock (Option)
    // undecided, then T. Option-Cmd-F is not sent: T ended the repeat.
    let rows = "\"Cmd-F\" = \"Right\"\n\"Option-Cmd-F\" = \"F7\"";
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"Option\" }\n";
    let cfg = config_suspended(&[
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
        ("modmaps/m.toml", mp),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig.down(KBD, "LEFTMETA").down(KBD, "F").repeat(KBD, "F");
    assert_eq!(rig.take_ev(), ["+RIGHT*"]);
    rig.down(KBD, "CAPSLOCK").down(KBD, "T");
    let ev = rig.take_ev();
    assert!(!ev.contains(&"+F7*".to_owned()), "no Option-Cmd-F: {ev:?}");
    assert_eq!(ev.first().map(String::as_str), Some("-RIGHT*"), "{ev:?}");
    rig.up(KBD, "T")
        .up(KBD, "F")
        .up(KBD, "CAPSLOCK")
        .up(KBD, "LEFTMETA");
    rig.take_ev();
    rig.assert_nothing_down();
}
