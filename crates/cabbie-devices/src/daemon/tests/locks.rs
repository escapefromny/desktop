//! Seeding the lock state from keyboards' LEDs: each lock only from a
//! keyboard that has that LED (an Apple keyboard has no Num Lock LED).
//! A lock no keyboard has seeded is unknown, and stays unknown when it is
//! pressed: cabbie cannot tell what the desktop turned it to (R-R1-B-6).

use super::*;
use crate::facts::Bits;
use crate::fixtures::*;

fn leds(numlock: bool, capslock: bool) -> Leds {
    Leds { numlock, capslock }
}

/// A rig whose keyboards report `states` when opened, started.
fn rig(devices: Vec<(&'static str, DeviceFacts)>, states: &[(&str, Leds)]) -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices,
        ..RigOptions::default()
    });
    for (event, l) in states {
        rig.led_states.lock().unwrap().insert((*event).into(), *l);
    }
    rig.daemon.start().unwrap();
    rig
}

fn locks(ops: &[Op]) -> Vec<Op> {
    ops.iter()
        .filter(|o| matches!(o, Op::Locks(..) | Op::Leds(..)))
        .cloned()
        .collect()
}

#[test]
fn an_apple_keyboard_seeds_caps_lock_but_not_num_lock() {
    // Its Num Lock LED state reads off: it has no such LED, so Num Lock
    // is unknown, not off.
    let mut rig = rig(
        vec![("event4", magic_keyboard())],
        &[("event4", leds(false, true))],
    );
    assert_eq!(locks(&rig.take()), [Op::Locks(None, Some(true))]);
    // A PC keyboard plugged in later has the Num Lock LED: it seeds Num
    // Lock, keeps the known Caps Lock, and is set to the result.
    rig.plug("event3", laptop_keyboard());
    rig.led_states
        .lock()
        .unwrap()
        .insert("event3".into(), leds(true, false));
    rig.msg(DeviceMsg::Appeared {
        event: "event3".into(),
    });
    let pc = rig.id("event3");
    assert_eq!(
        locks(&rig.take()),
        [
            Op::Locks(Some(true), Some(true)),
            Op::Leds(pc, leds(true, true))
        ]
    );
}

#[test]
fn the_first_keyboard_with_each_led_wins() {
    let rig = rig(
        vec![("event3", laptop_keyboard()), ("event9", combo_receiver())],
        &[("event3", leds(true, false)), ("event9", leds(false, true))],
    );
    let combo = rig.id("event9");
    assert_eq!(
        locks(&rig.take()),
        [
            Op::Locks(Some(true), Some(false)),
            Op::Leds(combo, leds(true, false))
        ]
    );
}

#[test]
fn a_keyboard_without_leds_seeds_nothing() {
    let mut bare = laptop_keyboard();
    bare.caps.led = Bits::default();
    let mut rig = rig(vec![("event3", bare)], &[("event3", leds(true, true))]);
    assert_eq!(locks(&rig.take()), []);
    // The locks start unknown, and a press leaves them unknown: no value
    // for the engine, no notification.
    rig.msg(k(rig.id("event3"), "NUMLOCK", 1));
    rig.msg(k(rig.id("event3"), "CAPSLOCK", 1));
    let ops = rig.take();
    assert!(
        !ops.iter()
            .any(|o| matches!(o, Op::Locks(..) | Op::LocksChanged(..))),
        "{ops:?}"
    );
}

#[test]
fn a_lock_pressed_while_unknown_is_seeded_later() {
    let mut rig = rig(
        vec![("event4", magic_keyboard())],
        &[("event4", leds(false, false))],
    );
    rig.take();
    // Num Lock is unknown; pressing it tells cabbie nothing about it.
    rig.msg(k(rig.id("event4"), "NUMLOCK", 1));
    assert_eq!(locks(&rig.take()), []);
    rig.plug("event3", laptop_keyboard());
    rig.led_states
        .lock()
        .unwrap()
        .insert("event3".into(), leds(true, true));
    rig.msg(DeviceMsg::Appeared {
        event: "event3".into(),
    });
    let pc = rig.id("event3");
    // Num Lock comes from the PC keyboard's LED; Caps Lock stays as the
    // Magic Keyboard's LED said.
    assert_eq!(
        locks(&rig.take()),
        [
            Op::Locks(Some(true), Some(false)),
            Op::Leds(pc, leds(true, false))
        ]
    );
}

#[test]
fn a_known_lock_cabbie_toggled_is_not_seeded_again() {
    let mut rig = rig(
        vec![("event4", magic_keyboard())],
        &[("event4", leds(false, false))],
    );
    rig.take();
    let kb = rig.id("event4");
    // Caps Lock is known (off): a press turns it on, and that is told.
    rig.msg(k(kb, "CAPSLOCK", 1));
    let ops = rig.take();
    assert!(ops.contains(&Op::Locks(None, Some(true))), "{ops:?}");
    assert!(
        ops.contains(&Op::LocksChanged(
            Some(leds(false, false)),
            leds(false, true)
        )),
        "{ops:?}"
    );
    rig.plug("event3", laptop_keyboard());
    rig.led_states
        .lock()
        .unwrap()
        .insert("event3".into(), leds(true, false));
    rig.msg(DeviceMsg::Appeared {
        event: "event3".into(),
    });
    let pc = rig.id("event3");
    // Caps Lock is not taken from it (cabbie toggled it); Num Lock is.
    assert_eq!(
        locks(&rig.take()),
        [
            Op::Locks(Some(true), Some(true)),
            Op::Leds(pc, leds(true, true))
        ]
    );
}

#[test]
fn an_apple_keyboard_alone_leaves_a_num_lock_modmap_to_the_desktop() {
    // The real engine: with Num Lock unknown, `numlock = false` does not
    // hold, so KP1 goes out as KP1 for the desktop to read, before and
    // after a Num Lock press.
    let pad =
        "[[modmap]]\nname = \"pad\"\nwhen = { numlock = false }\n[modmap.map]\nKP1 = \"END\"\n";
    let mut rig = RealRig::start_with_modmaps(vec![("event4", magic_keyboard())], "", pad);
    let kb = rig.id("event4");
    let kp1 = key("KP1").code();
    for _ in 0..2 {
        rig.msg(k(kb, "KP1", 1));
        rig.msg(k(kb, "KP1", 0));
        assert_eq!(keys(&rig.take()), [(kp1, 1), (kp1, 0)]);
        rig.msg(k(kb, "NUMLOCK", 1));
        rig.msg(k(kb, "NUMLOCK", 0));
        rig.take();
    }
}
