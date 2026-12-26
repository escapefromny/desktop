//! Modifier suspend (keys.md, Modifier suspend) on a manual clock: the
//! global 0 ms timeout, per-app overrides, a lone tap, a remapped combo
//! leaking no modifier, and resume on timeout.

mod common;

use std::time::Duration;

use common::*;

const FIREFOX: &str = "firefox";
const CALC: &str = "org.gnome.Calculator";

/// The shipped shape: 0 ms globally, 1 s for Firefox.
fn cfg() -> std::sync::Arc<cabbie_config::Config> {
    let settings = "[[timeouts.override]]\nwhen = { app = \"firefox\" }\nsuspend_ms = 1000\n";
    config(&[
        ("settings.toml", settings),
        (
            "keymaps/t.toml",
            &keymap("t", "{}", "\"Option-Left\" = \"Ctrl-Left\""),
        ),
    ])
}

#[test]
fn a_zero_timeout_emits_the_modifier_at_once() {
    // settings/suspend-global: in Calculator Option is emitted at once.
    let mut rig = Rig::new(&cfg());
    rig.focus(CALC).down(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["+LEFTALT"]);
    assert_eq!(rig.engine.next_deadline(), None, "nothing is suspended");
    rig.up(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["-LEFTALT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_zero_timeout_leaks_the_modifier_before_a_remap() {
    // The cost of instant modifiers: the remap lifts the Alt already down.
    let mut rig = Rig::new(&cfg());
    rig.focus(CALC)
        .down(KBD, "LEFTALT")
        .tap("LEFT")
        .up(KBD, "LEFTALT");
    assert_eq!(
        rig.take_ev(),
        [
            "+LEFTALT",
            "-LEFTALT*",
            "+LEFTCTRL*",
            "+LEFT*",
            "-LEFT*",
            "-LEFTCTRL*"
        ]
    );
    rig.assert_nothing_down();
}

#[test]
fn a_suspended_lone_tap_is_emitted_on_release() {
    // settings/suspend-firefox: Option held alone for 0.5 s emits nothing
    // before the release.
    let mut rig = Rig::new(&cfg());
    rig.focus(FIREFOX).down(KBD, "LEFTALT").wait(500);
    assert!(rig.take_ev().is_empty());
    rig.up(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["+LEFTALT", "-LEFTALT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_remapped_combo_leaks_no_modifier_while_suspended() {
    let mut rig = Rig::new(&cfg());
    rig.focus(FIREFOX)
        .down(KBD, "LEFTALT")
        .tap("LEFT")
        .wait(2000);
    rig.up(KBD, "LEFTALT");
    assert_eq!(
        rig.take_ev(),
        ["+LEFTCTRL*", "+LEFT*", "-LEFT*", "-LEFTCTRL*"],
        "no Alt, not even after the timeout: the key decided it"
    );
    rig.assert_nothing_down();
}

#[test]
fn the_timeout_emits_the_default_output_exactly_at_the_deadline() {
    let mut rig = Rig::new(&cfg());
    rig.focus(FIREFOX).down(KBD, "LEFTALT");
    let pressed = rig.engine.now();
    assert_eq!(
        rig.engine.next_deadline(),
        Some(pressed + Duration::from_millis(1000))
    );
    rig.advance(999);
    rig.engine.tick(&mut rig.out);
    assert!(rig.take_ev().is_empty(), "not yet");
    rig.advance(1);
    rig.engine.tick(&mut rig.out);
    assert_eq!(rig.take_ev(), ["+LEFTALT"]);
    assert_eq!(rig.engine.next_deadline(), None);
    // Resumed: a key goes out with it, and its release is no lone tap.
    rig.tap("A").up(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["+A", "-A", "-LEFTALT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_resumed_modifier_is_lifted_for_a_remap() {
    let mut rig = Rig::new(&cfg());
    rig.focus(FIREFOX).down(KBD, "LEFTALT").wait(1000);
    assert_eq!(rig.take_ev(), ["+LEFTALT"]);
    rig.tap("LEFT").up(KBD, "LEFTALT");
    assert_eq!(
        rig.take_ev(),
        ["-LEFTALT*", "+LEFTCTRL*", "+LEFT*", "-LEFT*", "-LEFTCTRL*"]
    );
    rig.assert_nothing_down();
}

#[test]
fn each_role_times_out_from_its_own_press() {
    let mut rig = Rig::new(&cfg());
    rig.focus(FIREFOX).down(KBD, "LEFTALT").advance(400);
    rig.down(KBD, "LEFTSHIFT");
    rig.wait(600);
    assert_eq!(rig.take_ev(), ["+LEFTALT"]);
    rig.wait(399);
    assert!(rig.take_ev().is_empty());
    rig.wait(1);
    assert_eq!(rig.take_ev(), ["+LEFTSHIFT"]);
    rig.up(KBD, "LEFTSHIFT").up(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["-LEFTSHIFT", "-LEFTALT"]);
}

#[test]
fn the_override_follows_focus() {
    let mut rig = Rig::new(&cfg());
    rig.focus(FIREFOX).down(KBD, "LEFTALT");
    assert!(rig.take_ev().is_empty());
    rig.up(KBD, "LEFTALT").take_ev();
    rig.focus(CALC).down(KBD, "LEFTALT");
    assert_eq!(rig.take_ev(), ["+LEFTALT"]);
    rig.up(KBD, "LEFTALT").take_ev();
    rig.focus(FIREFOX).down(KBD, "LEFTALT");
    assert!(rig.take_ev().is_empty());
}

#[test]
fn a_global_timeout_applies_everywhere_without_an_override() {
    let cfg = config(&[("settings.toml", "[timeouts]\nsuspend_ms = 250\n")]);
    let mut rig = Rig::new(&cfg);
    rig.focus(CALC).down(KBD, "LEFTMETA").wait(249);
    assert!(rig.take_ev().is_empty());
    rig.wait(1);
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
}

#[test]
fn a_tap_and_hold_role_is_suspended_from_its_press() {
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\n";
    let settings = "[timeouts]\nsuspend_ms = 1500\nmultipurpose_ms = 1000\n";
    let cfg = config(&[("settings.toml", settings), ("modmaps/m.toml", mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(CALC).down(KBD, "CAPSLOCK").wait(1000);
    assert!(rig.take_ev().is_empty(), "a held role now, still suspended");
    rig.wait(499);
    assert!(rig.take_ev().is_empty());
    rig.wait(1);
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
}

#[test]
fn a_tap_and_hold_role_with_a_zero_timeout_goes_out_when_it_resolves() {
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\n";
    let cfg = config(&[("modmaps/m.toml", mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(CALC).down(KBD, "CAPSLOCK").tap("C");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL", "+C", "-C"]);
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
}

#[test]
fn a_lone_tap_of_a_suspended_role_is_its_default_output() {
    // Physical Ctrl emits Super in GUI apps: a lone tap is a Super tap.
    let cfg = config_suspended(&[]);
    let mut rig = Rig::new(&cfg);
    rig.focus(CALC).tap("LEFTCTRL");
    assert_eq!(rig.take_ev(), ["+LEFTMETA", "-LEFTMETA"]);
}

#[test]
fn a_lone_cmd_tap_leaves_a_held_raw_ctrl_down() {
    // Cmd's default output is Left Ctrl, already down for the raw key: the
    // lone tap must not press and lift it under the held CapsLock.
    let mp =
        "[[modmap]]\nname = \"m\"\nwhen = {}\n[modmap.map]\nCAPSLOCK = { raw = \"LEFTCTRL\" }\n";
    let cfg = config_suspended(&[("modmaps/m.toml", mp)]);
    let mut rig = Rig::new(&cfg);
    rig.focus(CALC).down(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    rig.tap("LEFTMETA");
    assert!(rig.take_ev().is_empty(), "the lone tap emits nothing");
    assert_eq!(rig.down_now(), ["LEFTCTRL"]);
    rig.up(KBD, "CAPSLOCK");
    assert_eq!(rig.take_ev(), ["-LEFTCTRL"]);
    rig.assert_nothing_down();
}
