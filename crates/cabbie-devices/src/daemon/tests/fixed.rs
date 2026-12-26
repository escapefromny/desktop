//! The engine's fixed keys driving the daemon: F16 and Left Ctrl + Left
//! Alt + Escape held 2 s disable it, F15 dumps diagnostics (keys.md,
//! Lifecycle).

use std::time::Duration;

use cabbie_core::EMERGENCY_HOLD;

use super::*;
use crate::fixtures::*;

fn rig() -> RealRig {
    RealRig::start(vec![("event4", magic_keyboard()), ("event5", mouse())], "")
}

fn code(name: &str) -> u16 {
    key(name).code()
}

/// Asserts the emergency release happened: every key written was
/// released before the keyboard was closed, it is disabled, and the
/// pointer is still watched.
fn assert_released_then_disabled(rig: &RealRig, ops: &[Op]) {
    let kb = rig.id("event4");
    let close = ops.iter().position(|o| *o == Op::Close(kb));
    let close = close.unwrap_or_else(|| panic!("never closed: {ops:?}"));
    assert_eq!(left_down(&ops[..close]), [] as [u16; 0], "{ops:?}");
    assert!(!rig.daemon.is_enabled());
    assert_eq!(rig.state("event4"), DeviceState::Disabled);
    assert_eq!(rig.state("event5"), DeviceState::Watched);
    assert!(
        !ops.iter().any(|o| matches!(o, Op::Effect(..))),
        "the effects handler saw it: {ops:?}"
    );
}

#[test]
fn f16_releases_every_held_key_then_disables() {
    let mut rig = rig();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.msg(k(kb, "B", 1));
    assert_eq!(keys(&rig.take()), [(code("A"), 1), (code("B"), 1)]);
    rig.msg(k(kb, "F16", 1));
    let ops = rig.take();
    assert_released_then_disabled(&rig, &ops);
    assert!(
        !keys(&ops).iter().any(|&(c, _)| c == code("F16")),
        "{ops:?}"
    );
    // Disabled: the engine is fed nothing.
    rig.msg(k(kb, "F16", 0));
    rig.msg(k(kb, "C", 1));
    assert_eq!(keys(&rig.take()), []);
    // Only SetEnabled(true) brings it back, and keys flow again.
    rig.control(Control::SetEnabled(true));
    assert_eq!(rig.state("event4"), DeviceState::Grabbed);
    rig.take();
    rig.msg(k(kb, "C", 1));
    rig.msg(k(kb, "C", 0));
    assert_eq!(keys(&rig.take()), [(code("C"), 1), (code("C"), 0)]);
}

#[test]
fn ctrl_alt_escape_held_for_the_hold_time_disables() {
    let mut rig = rig();
    let kb = rig.id("event4");
    for name in ["LEFTCTRL", "LEFTALT", "ESC"] {
        rig.msg(k(kb, name, 1));
    }
    rig.advance(EMERGENCY_HOLD - Duration::from_millis(1));
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.state("event4"), DeviceState::Grabbed);
    rig.advance(Duration::from_millis(1));
    let ops = rig.take();
    assert_released_then_disabled(&rig, &ops);
    assert!(keys(&ops).contains(&(code("ESC"), 0)), "{ops:?}");
}

#[test]
fn letting_go_of_the_chord_early_keeps_cabbie_enabled() {
    let mut rig = rig();
    let kb = rig.id("event4");
    for name in ["LEFTCTRL", "LEFTALT", "ESC"] {
        rig.msg(k(kb, name, 1));
    }
    rig.advance(Duration::from_millis(1500));
    rig.msg(k(kb, "ESC", 0));
    rig.advance(Duration::from_secs(5));
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.state("event4"), DeviceState::Grabbed);
}

#[test]
fn f15_dumps_diagnostics_and_changes_nothing() {
    let mut rig = rig();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.take();
    rig.msg(k(kb, "F15", 1));
    rig.msg(k(kb, "F15", 2));
    rig.msg(k(kb, "F15", 0));
    // Nothing written, nothing for the effects handler.
    assert_eq!(rig.take(), []);
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.state("event4"), DeviceState::Grabbed);
    rig.msg(k(kb, "A", 0));
    assert_eq!(keys(&rig.take()), [(code("A"), 0)]);
}
