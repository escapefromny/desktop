//! When the daemon tells its observer that something worth reporting may
//! have changed, and when it does not.

use cabbie_config::{Setting, SettingValue};

use super::*;
use crate::fixtures::*;

fn observed(ops: &[Op]) -> Vec<Op> {
    ops.iter()
        .filter(|o| matches!(o, Op::Observed(..)))
        .cloned()
        .collect()
}

fn rig() -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices: vec![
            ("event3", laptop_keyboard()),
            ("event4", magic_keyboard()),
            ("event5", mouse()),
        ],
        ..RigOptions::default()
    });
    rig.daemon
        .set_observer(Box::new(FakeObserver(rig.log.clone())));
    rig
}

fn started() -> Rig {
    let mut rig = rig();
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

#[test]
fn start_is_observed_once_with_every_record() {
    let mut rig = rig();
    rig.daemon.start().unwrap();
    assert_eq!(observed(&rig.take()), [Op::Observed(true, 3)]);
}

#[test]
fn every_control_request_is_observed_after_it_applies() {
    let mut rig = started();
    rig.control(Control::SetEnabled(false));
    let ops = rig.take();
    assert_eq!(ops.last(), Some(&Op::Observed(false, 3)), "{ops:?}");
    assert_eq!(observed(&ops).len(), 1);
    rig.control(Control::Inspect(Box::new(|_, _| {})));
    rig.control(Control::DumpDiagnostics);
    rig.control(Control::Run(Box::new(|_, _| {})));
    rig.control(Control::Setting(
        Setting::MultiLang,
        SettingValue::Bool(true),
    ));
    assert_eq!(observed(&rig.take()).len(), 4);
}

#[test]
fn shutdown_is_not_observed() {
    let mut rig = started();
    assert!(rig.control(Control::Shutdown("test".into())).is_some());
    assert_eq!(observed(&rig.take()), []);
}

#[test]
fn devices_coming_and_going_are_observed() {
    let mut rig = started();
    rig.plug("event7", mouse_at("event7"));
    rig.msg(DeviceMsg::Appeared {
        event: "event7".into(),
    });
    assert_eq!(observed(&rig.take()), [Op::Observed(true, 4)]);
    rig.unplug("event7");
    rig.msg(DeviceMsg::Removed {
        event: "event7".into(),
    });
    assert_eq!(observed(&rig.take()), [Op::Observed(true, 3)]);
    let kb = rig.id("event4");
    rig.msg(DeviceMsg::Gone {
        dev: kb,
        error: "read failed".into(),
    });
    assert_eq!(observed(&rig.take()), [Op::Observed(true, 3)]);
}

#[test]
fn keys_are_observed_only_when_another_keyboard_starts_typing() {
    let mut rig = started();
    let (laptop, magic) = (rig.id("event3"), rig.id("event4"));
    rig.msg(k(laptop, "A", 1));
    assert_eq!(observed(&rig.take()).len(), 1, "the first keyboard");
    for (code, value) in [("A", 2), ("A", 0), ("B", 1), ("B", 0)] {
        rig.msg(k(laptop, code, value));
    }
    assert_eq!(observed(&rig.take()), [], "the same keyboard");
    // A release from the other keyboard is not a switch; a press is.
    rig.msg(k(magic, "C", 0));
    assert_eq!(observed(&rig.take()), []);
    rig.msg(k(magic, "C", 1));
    let ops = rig.take();
    assert_eq!(observed(&ops).len(), 1);
    assert_eq!(ops.last(), Some(&Op::Observed(true, 3)), "after the key");
}

#[test]
fn pointer_activity_is_not_observed() {
    let mut rig = started();
    let mouse = rig.id("event5");
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    assert_eq!(observed(&rig.take()), []);
}

#[test]
fn engine_effects_are_observed_before_they_run() {
    let mut rig = started();
    rig.control(Control::Run(Box::new(|_, out| {
        out.push(OutEvent::Effect(Effect::Notify("hi".into())));
    })));
    let ops = rig.take();
    let observe = ops.iter().position(|o| matches!(o, Op::Observed(..)));
    let effect = ops.iter().position(|o| matches!(o, Op::Effect(..)));
    assert!(observe.unwrap() < effect.unwrap(), "{ops:?}");
}

#[test]
fn the_daemons_own_effects_are_observed_after_they_apply() {
    let mut rig = started();
    let kb = rig.id("event4");
    rig.msg(k(kb, "F16", 1));
    let ops = rig.take();
    assert!(!rig.daemon.is_enabled());
    // Observed before the effect runs (still enabled), then after it
    // applied, once every keyboard is closed.
    assert_eq!(ops.first(), Some(&Op::Observed(true, 3)), "{ops:?}");
    let closed = ops.iter().rposition(|o| matches!(o, Op::Close(_)));
    let after = ops.iter().position(|o| *o == Op::Observed(false, 3));
    assert!(closed.unwrap() < after.unwrap(), "{ops:?}");
}

#[test]
fn a_retried_device_is_observed() {
    let mut rig = started();
    rig.outcome("event7", &[Outcome::Permission]);
    rig.plug("event7", mouse_at("event7"));
    rig.msg(DeviceMsg::Appeared {
        event: "event7".into(),
    });
    rig.take();
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(observed(&rig.take()), [Op::Observed(true, 4)]);
    assert_eq!(rig.state("event7"), Some(DeviceState::Watched));
    // A timer with nothing to retry is not observed.
    rig.daemon.timers();
    assert_eq!(observed(&rig.take()), []);
}

#[test]
fn lock_changes_reach_the_effects_handler_but_open_time_leds_do_not() {
    // A keyboard with both LEDs (the Magic Keyboard has no Num Lock LED).
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", laptop_keyboard())],
        leds: Some(Leds {
            numlock: true,
            capslock: false,
        }),
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    assert!(!rig.take().iter().any(|o| matches!(o, Op::LocksChanged(..))));
    let kb = rig.id("event4");
    rig.msg(k(kb, "CAPSLOCK", 1));
    let before = Leds {
        numlock: true,
        capslock: false,
    };
    let after = Leds {
        numlock: true,
        capslock: true,
    };
    assert!(rig.take().contains(&Op::LocksChanged(Some(before), after)));
    rig.msg(k(kb, "CAPSLOCK", 0));
    rig.msg(k(kb, "A", 1));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::LocksChanged(..))));
}

#[test]
fn a_lock_pressed_before_any_keyboard_reported_leds_is_not_reported() {
    // cabbie does not know what the desktop turned it to (R-R1-B-6).
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.msg(k(kb, "NUMLOCK", 1));
    rig.msg(k(kb, "CAPSLOCK", 1));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::LocksChanged(..))));
}
