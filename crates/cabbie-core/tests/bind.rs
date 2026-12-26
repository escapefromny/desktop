//! Bound output (keys.md, Bound output): a `bind` keeps its output
//! modifiers down while the input role stays held, across repeated presses.

mod common;

use common::*;

const APP: &str = "org.gnome.Calculator";

fn cfg() -> std::sync::Arc<cabbie_config::Config> {
    let rows = "\"Cmd-Tab\" = { bind = \"Alt-Tab\" }\n\"Shift-Cmd-Tab\" = { bind = \"Shift-Alt-Tab\" }\nF1 = { bind = \"Alt-Tab\" }\n\"Cmd-Q\" = \"Ctrl-Q\"";
    config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))])
}

#[test]
fn bind_holds_alt_across_repeated_tab_presses() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .tap("TAB")
        .tap("TAB")
        .tap("TAB");
    assert_eq!(
        rig.take_ev(),
        [
            "+LEFTALT*",
            "+TAB*",
            "-TAB*",
            "+TAB*",
            "-TAB*",
            "+TAB*",
            "-TAB*"
        ]
    );
    assert_eq!(
        rig.down_now(),
        ["LEFTALT"],
        "Alt stays down: the switcher stays open"
    );
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"], "releasing Cmd picks the app");
    rig.assert_nothing_down();
}

#[test]
fn bind_with_a_zero_suspend_timeout_lifts_the_resumed_modifier_once() {
    let rows = "\"Cmd-Tab\" = { bind = \"Alt-Tab\" }";
    let cfg = config(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA").tap("TAB").tap("TAB");
    assert_eq!(
        rig.take_ev(),
        [
            "+LEFTCTRL",
            "-LEFTCTRL*",
            "+LEFTALT*",
            "+TAB*",
            "-TAB*",
            "+TAB*",
            "-TAB*"
        ]
    );
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn shift_steps_backwards_without_letting_go_of_alt() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).down(KBD, "LEFTMETA").tap("TAB");
    rig.down(KBD, "LEFTSHIFT").tap("TAB").up(KBD, "LEFTSHIFT");
    rig.tap("TAB");
    assert_eq!(
        rig.take_ev(),
        [
            "+LEFTALT*",
            "+TAB*",
            "-TAB*",
            "+LEFTSHIFT*",
            "+TAB*",
            "-TAB*",
            "-LEFTSHIFT*",
            "+TAB*",
            "-TAB*"
        ]
    );
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn releasing_cmd_before_tab_lets_go_of_both() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "TAB")
        .take_ev();
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-TAB*", "-LEFTALT*"]);
    rig.up(KBD, "TAB");
    assert!(rig.take_ev().is_empty(), "Tab was already released");
    rig.assert_nothing_down();
}

#[test]
fn another_combo_while_bound_keeps_the_bind_for_the_next_press() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).down(KBD, "LEFTMETA").tap("TAB").tap("Q");
    assert_eq!(
        rig.take_ev(),
        [
            "+LEFTALT*",
            "+TAB*",
            "-TAB*",
            "-LEFTALT*",
            "+LEFTCTRL*",
            "+Q*",
            "-Q*",
            "-LEFTCTRL*",
            "+LEFTALT*"
        ]
    );
    // Alt is back down as Q's chord ends, not when the next Tab goes
    // down: the bind holds it while Cmd is held (keys.md, Bound output).
    assert_eq!(rig.down_now(), ["LEFTALT"]);
    rig.tap("TAB");
    assert_eq!(rig.take_ev(), ["+TAB*", "-TAB*"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
}

#[test]
fn a_bind_with_no_role_held_is_a_plain_chord() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP).tap("F1");
    assert_eq!(rig.take_ev(), ["+LEFTALT*", "+TAB*", "-TAB*", "-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn removing_the_keyboard_mid_bind_releases_everything() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "TAB")
        .take_ev();
    rig.engine.remove_device(KBD, &mut rig.out);
    assert_eq!(rig.take_ev(), ["-TAB*", "-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn a_bind_held_by_a_role_on_the_other_keyboard() {
    let mut rig = Rig::new(&cfg());
    rig.engine.add_device(
        KBD2,
        cabbie_core::DeviceInfo {
            name: "kbd two".into(),
            detected: Some(cabbie_config::KbType::Apple),
            keypad_excluded: false,
        },
    );
    rig.focus(APP).down(KBD2, "LEFTMETA").tap("TAB").tap("TAB");
    rig.take_ev();
    assert_eq!(rig.down_now(), ["LEFTALT"]);
    rig.up(KBD2, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
}

#[test]
fn releasing_cmd_before_shift_ends_the_bind() {
    // keys.md, Bound output: "releasing Cmd picks the app". Shift steps
    // backwards through the switcher; it does not hold the bind.
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "LEFTSHIFT")
        .tap("TAB");
    assert_eq!(
        rig.take_ev(),
        ["+LEFTALT*", "+LEFTSHIFT*", "+TAB*", "-TAB*"]
    );
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*", "-LEFTSHIFT*"], "picks the app");
    rig.tap("A");
    assert_eq!(rig.take_ev(), ["+LEFTSHIFT", "+A", "-A"], "Shift-A, no Alt");
    rig.up(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFTSHIFT"]);
    rig.assert_nothing_down();
}

#[test]
fn releasing_shift_first_keeps_the_bind_until_cmd_comes_up() {
    let mut rig = Rig::new(&cfg());
    rig.focus(APP)
        .down(KBD, "LEFTMETA")
        .down(KBD, "LEFTSHIFT")
        .tap("TAB")
        .take_ev();
    rig.up(KBD, "LEFTSHIFT");
    assert!(
        rig.down_now().contains(&"LEFTALT".to_owned()),
        "the switcher stays open"
    );
    rig.take_ev();
    rig.up(KBD, "LEFTMETA");
    assert!(rig.take_ev().contains(&"-LEFTALT*".to_owned()));
    rig.assert_nothing_down();
}

#[test]
fn a_bind_with_only_shift_held_is_held_by_shift() {
    let rows = "\"Shift-F2\" = { bind = \"Alt-Tab\" }";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTSHIFT").tap("F2").tap("F2");
    assert_eq!(
        rig.take_ev(),
        ["+LEFTALT*", "+TAB*", "-TAB*", "+TAB*", "-TAB*"]
    );
    rig.up(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn a_later_bind_with_cmd_held_is_not_held_by_shift_too() {
    // config-extensions.md: Shift holds a bind only when no other role is
    // held. A Shift-only bind first marks Shift; the Cmd bind that follows
    // while Shift is still down is held by Cmd alone.
    let rows =
        "\"Shift-F2\" = { bind = \"Alt-Tab\" }\n\"Shift-Cmd-Tab\" = { bind = \"Shift-Alt-Tab\" }";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP)
        .down(KBD, "LEFTSHIFT")
        .tap("F2")
        .down(KBD, "LEFTMETA")
        .tap("TAB")
        .take_ev();
    rig.up(KBD, "LEFTMETA");
    assert!(
        rig.take_ev().contains(&"-LEFTALT*".to_owned()),
        "releasing Cmd picks the app"
    );
    assert!(!rig.down_now().contains(&"LEFTALT".to_owned()));
    rig.tap("A");
    assert_eq!(rig.take_ev(), ["+LEFTSHIFT", "+A", "-A"], "Shift-A, no Alt");
    rig.up(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFTSHIFT"]);
    rig.assert_nothing_down();
}

#[test]
fn a_shift_only_bind_after_a_cmd_bind_is_still_held_by_cmd() {
    // The other order: Cmd binds, then (Cmd released) Shift binds alone.
    let rows = "\"Shift-F2\" = { bind = \"Alt-Tab\" }\n\"Cmd-Tab\" = { bind = \"Alt-Tab\" }";
    let cfg = config_suspended(&[("keymaps/t.toml", &keymap("t", "{}", rows))]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP).down(KBD, "LEFTMETA").tap("TAB");
    rig.up(KBD, "LEFTMETA").take_ev();
    rig.assert_nothing_down();
    rig.down(KBD, "LEFTSHIFT").tap("F2").take_ev();
    assert_eq!(rig.down_now(), ["LEFTALT"], "Shift alone holds its bind");
    rig.up(KBD, "LEFTSHIFT");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}
