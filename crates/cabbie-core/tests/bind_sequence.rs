//! A `bind` at the end of a sequence (docs/config-extensions.md): the
//! elements before it are emitted first, then the bind holds its output
//! modifiers while the input role stays held, exactly as a whole-entry
//! bind does (keys.md, Bound output). The sequence fires once per press.

mod common;

use cabbie_config::StateValue;
use common::*;

const APP: &str = "org.gnome.Calculator";

const STATES: &str =
    "[state.dk]\ndefault = \"\"\nreset = \"next_key\"\n[state.flag]\ndefault = true\n";

/// The dead-key shape: with an accent pending, Cmd-Tab types it, binds
/// Alt-Tab and clears it; otherwise Cmd-Tab is a plain bind.
fn files() -> [(&'static str, String); 3] {
    let pending = "\"Cmd-Tab\" = [{ unicode = \"$dk\" }, { bind = \"Alt-Tab\" }, { set = \"dk\", value = \"\" }]";
    let rows = [
        "\"Cmd-Tab\" = { bind = \"Alt-Tab\" }",
        "F1 = [{ text = \"x\" }, { bind = \"Alt-Tab\" }]",
        "\"Cmd-F1\" = [{ text = \"x\" }, { bind = \"Alt-Tab\" }, { set = \"flag\", value = false }]",
        "\"Cmd-Q\" = [{ text = \"q\" }, { latch = \"flag\", on = { bind = \"Alt-Grave\" }, off = \"B\", then = \"keep\" }]",
    ]
    .join("\n");
    [
        ("settings.toml", STATES.to_owned()),
        (
            "keymaps/10.toml",
            keymap("pending", "{ state = { dk = \"´\" } }", pending),
        ),
        ("keymaps/20.toml", keymap("gui", "{}", &rows)),
    ]
}

fn borrowed<'a>(files: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    files.iter().map(|(p, t)| (*p, t.as_str())).collect()
}

/// A rig on the config above, with the suspend timeout long enough that a
/// held role never goes out on its own.
fn rig() -> Rig {
    let files = files();
    Rig::new(&config_suspended(&borrowed(&files)))
}

fn state(rig: &Rig, name: &str) -> StateValue {
    let id = rig.engine.config().states().find(name).unwrap();
    rig.engine.state()[id.index()].clone()
}

fn arm_acute(rig: &mut Rig) {
    let id = rig.engine.config().states().find("dk").unwrap();
    rig.engine
        .set_state(id, StateValue::Str("´".into()))
        .unwrap();
}

const ACUTE: [&str; 4] = ["Ctrl-Shift-U", "B", "4", "SPACE"];

#[test]
fn the_accent_is_typed_then_alt_stays_down_across_tabs() {
    let mut rig = rig();
    rig.focus(APP);
    arm_acute(&mut rig);
    rig.down(KBD, "LEFTMETA").tap("TAB");
    let mut first = ACUTE.to_vec();
    first.push("Alt-TAB");
    assert_eq!(rig.take(), first);
    assert_eq!(rig.down_now(), ["LEFTALT"], "the switcher stays open");
    assert_eq!(state(&rig, "dk"), StateValue::Str("".into()));
    // The accent is gone, so the next Tab is the plain bind: Alt is
    // already down and only Tab goes out.
    rig.tap("TAB").tap("TAB");
    assert_eq!(rig.take_ev(), ["+TAB*", "-TAB*", "+TAB*", "-TAB*"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"], "releasing Cmd picks the app");
    rig.assert_nothing_down();
}

#[test]
fn the_sets_after_the_bind_apply() {
    let mut rig = rig();
    rig.focus(APP).down(KBD, "LEFTMETA").tap("F1");
    assert_eq!(state(&rig, "flag"), StateValue::Bool(false));
    assert_eq!(rig.take(), ["X", "Alt-TAB"]);
    assert_eq!(rig.down_now(), ["LEFTALT"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn with_no_role_held_it_ends_in_a_plain_chord() {
    let mut rig = rig();
    rig.focus(APP).tap("F1");
    let ev = rig.take_ev();
    assert_eq!(
        ev[ev.len() - 4..],
        ["+LEFTALT*", "+TAB*", "-TAB*", "-LEFTALT*"],
        "{ev:?}"
    );
    rig.assert_nothing_down();
}

#[test]
fn holding_the_key_fires_the_sequence_once() {
    let mut rig = rig();
    rig.focus(APP);
    arm_acute(&mut rig);
    rig.down(KBD, "LEFTMETA").down(KBD, "TAB").take_ev();
    rig.repeat(KBD, "TAB").repeat(KBD, "TAB");
    assert!(rig.take_ev().is_empty(), "a sequence never repeats");
    rig.up(KBD, "TAB");
    assert!(rig.take_ev().is_empty(), "Tab was already released");
    assert_eq!(rig.down_now(), ["LEFTALT"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn a_bind_in_a_latch_branch_inside_a_sequence_holds_too() {
    let mut rig = rig();
    rig.focus(APP).down(KBD, "LEFTMETA").tap("Q");
    assert_eq!(rig.take(), ["Q", "Alt-GRAVE"]);
    assert_eq!(rig.down_now(), ["LEFTALT"]);
    rig.up(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["-LEFTALT*"]);
    rig.assert_nothing_down();
}

#[test]
fn an_app_change_mid_bind_releases_alt() {
    let mut rig = rig();
    rig.focus(APP);
    arm_acute(&mut rig);
    rig.down(KBD, "LEFTMETA").tap("TAB").take_ev();
    rig.focus("org.gnome.TextEditor");
    assert_eq!(rig.take_ev(), ["-LEFTALT"]);
    rig.up(KBD, "LEFTMETA");
    assert!(rig.take_ev().is_empty(), "the bind was dropped");
    rig.assert_nothing_down();
}

#[test]
fn with_a_zero_suspend_timeout_nothing_is_left_down() {
    // Cmd goes out as Ctrl at once and is lifted by the sequence.
    let files = files();
    let mut rig = Rig::new(&config(&borrowed(&files)));
    rig.focus(APP);
    arm_acute(&mut rig);
    rig.down(KBD, "LEFTMETA");
    assert_eq!(rig.take_ev(), ["+LEFTCTRL"]);
    rig.tap("TAB");
    assert_eq!(rig.down_now(), ["LEFTALT"]);
    rig.tap("TAB");
    rig.up(KBD, "LEFTMETA");
    let ev = rig.take_ev();
    assert_eq!(
        ev[ev.len() - 3..],
        ["+TAB*", "-TAB*", "-LEFTALT*"],
        "{ev:?}"
    );
    rig.assert_nothing_down();
}
