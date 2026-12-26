//! Timeout overrides gated on the per-key `when` parts (keys.md, Features
//! and settings: "The first matching override wins, separately for each
//! timeout"). NumLock, CapsLock and state can change between key presses
//! without any focus or device change, so an override on them is decided
//! when the timeout is used, not when the keymap lists were last built.

mod common;

use std::time::Duration;

use cabbie_config::StateValue;
use common::*;

const APP: &str = "org.gnome.Calculator";

/// CapsLock taps Esc and holds Shift, 1 s by default; `when` gets 200 ms.
/// F1 latches `fast`, a bool state variable starting false.
fn rig(when: &str) -> Rig {
    let settings = format!(
        "[state.fast]\ndefault = false\n[[timeouts.override]]\nwhen = {when}\nmultipurpose_ms = 200\n"
    );
    let mp = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nF9 = { tap = \"ESC\", hold = \"LEFTSHIFT\" }\n";
    let rows = "F1 = { set = \"fast\", value = true }";
    let cfg = config(&[
        ("settings.toml", &settings),
        ("modmaps/m.toml", mp),
        ("keymaps/t.toml", &keymap("t", "{}", rows)),
    ]);
    let mut rig = Rig::new(&cfg);
    rig.focus(APP);
    rig.tap("A").take_ev(); // the device's lists are built now
    rig
}

/// How long a press of F9 waits before it resolves as its hold.
fn hold_after(rig: &mut Rig) -> Duration {
    rig.down(KBD, "F9");
    let at = rig.engine.next_deadline().expect("F9 is pending");
    let wait = at - rig.engine.now();
    rig.up(KBD, "F9").take_ev();
    wait
}

#[test]
fn a_capslock_override_follows_the_led() {
    let mut rig = rig("{ capslock = true }");
    assert_eq!(hold_after(&mut rig), Duration::from_secs(1));
    rig.engine.set_locks(false, true);
    assert_eq!(hold_after(&mut rig), Duration::from_millis(200));
    rig.engine.set_locks(false, false);
    assert_eq!(hold_after(&mut rig), Duration::from_secs(1));
}

#[test]
fn a_numlock_override_follows_the_led() {
    let mut rig = rig("{ numlock = true }");
    assert_eq!(hold_after(&mut rig), Duration::from_secs(1));
    rig.engine.set_locks(true, false);
    assert_eq!(hold_after(&mut rig), Duration::from_millis(200));
}

#[test]
fn a_state_override_follows_set_state() {
    let mut rig = rig("{ state = { fast = true } }");
    let fast = rig.engine.config().states().find("fast").unwrap();
    assert_eq!(hold_after(&mut rig), Duration::from_secs(1));
    rig.engine.set_state(fast, StateValue::Bool(true)).unwrap();
    assert_eq!(hold_after(&mut rig), Duration::from_millis(200));
}

#[test]
fn a_state_override_follows_a_set_action() {
    let mut rig = rig("{ state = { fast = true } }");
    rig.tap("F1").take_ev();
    assert_eq!(hold_after(&mut rig), Duration::from_millis(200));
}

#[test]
fn the_focus_parts_of_an_override_still_apply() {
    let mut rig = rig("{ app = \"other\", capslock = true }");
    rig.engine.set_locks(false, true);
    assert_eq!(hold_after(&mut rig), Duration::from_secs(1), "wrong app");
    rig.focus("other");
    assert_eq!(hold_after(&mut rig), Duration::from_millis(200));
    rig.engine.set_locks(false, false);
    assert_eq!(hold_after(&mut rig), Duration::from_secs(1), "LED off");
}
