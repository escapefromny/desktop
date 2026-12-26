//! Every path that grabs a keyboard defers the grab while something on it
//! is down (R-X-B-1): start (`held.rs`), hotplug, a retry, enabling, and
//! a reload that newly includes it.

use std::sync::Arc;

use super::*;
use crate::fixtures::*;

fn awaiting(serial: u64) -> Option<DeviceState> {
    Some(DeviceState::AwaitingRelease { serial })
}

fn started(devices: Vec<(&'static str, DeviceFacts)>) -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices,
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

fn appeared(rig: &mut Rig, event: &str) {
    rig.msg(DeviceMsg::Appeared {
        event: event.into(),
    });
}

fn reload(rig: &mut Rig, toml: &str) {
    let cfg = Arc::new(config(toml));
    rig.control(Control::Reload(Box::new(Reload {
        features: cfg.features(),
        settings: *cfg.settings(),
        config: cfg,
    })));
}

fn added(ops: &[Op], dev: DeviceId) -> bool {
    ops.iter().any(|o| matches!(o, Op::Add(d, _) if *d == dev))
}

#[test]
fn a_keyboard_plugged_in_with_a_key_down_waits() {
    let mut rig = started(vec![]);
    rig.daemon
        .set_observer(Box::new(FakeObserver(rig.log.clone())));
    rig.plug("event4", magic_keyboard());
    rig.outcome("event4", &[Outcome::Held]);
    appeared(&mut rig, "event4");
    assert_eq!(rig.state("event4"), awaiting(1));
    let apple = rig.id("event4");
    let ops = rig.take();
    assert!(!added(&ops, apple), "{ops:?}");
    assert!(matches!(ops.last(), Some(Op::Observed(true, 1))), "{ops:?}");
    // Its node changing again (udev) does not reopen it.
    appeared(&mut rig, "event4");
    assert_eq!(rig.state("event4"), awaiting(1));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::Open(..))));
    rig.msg(DeviceMsg::Grabbed {
        dev: apple,
        serial: 1,
        leds: None,
    });
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert!(added(&rig.take(), apple));
}

#[test]
fn a_retried_keyboard_with_a_key_down_waits() {
    let mut rig = started(vec![]);
    rig.plug("event4", magic_keyboard());
    rig.outcome("event4", &[Outcome::Permission, Outcome::Held]);
    appeared(&mut rig, "event4");
    assert!(matches!(
        rig.state("event4"),
        Some(DeviceState::Waiting { attempts: 1, .. })
    ));
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(rig.state("event4"), awaiting(1));
    // Waiting for a release is not a retry: no timer is due.
    assert_eq!(rig.daemon.deadline(), None);
    assert!(!added(&rig.take(), rig.id("event4")));
}

#[test]
fn enabling_with_a_key_down_waits() {
    let mut rig = started(vec![("event4", magic_keyboard())]);
    let apple = rig.id("event4");
    rig.control(Control::SetEnabled(false));
    rig.take();
    rig.outcome("event4", &[Outcome::Held]);
    rig.control(Control::SetEnabled(true));
    assert!(rig.daemon.is_enabled());
    assert_eq!(rig.state("event4"), awaiting(1));
    assert!(!added(&rig.take(), apple));
}

#[test]
fn a_keyboard_a_reload_includes_with_a_key_down_waits() {
    let mut rig = started(vec![("event20", rustdesk())]);
    assert_eq!(rig.state("event20"), Some(DeviceState::Left));
    rig.outcome("event20", &[Outcome::Held]);
    reload(
        &mut rig,
        "[devices]\ninclude = [\"RustDesk UInput Keyboard\"]\n",
    );
    assert_eq!(rig.state("event20"), awaiting(1));
    let id = rig.id("event20");
    assert!(!added(&rig.take(), id));
    // A reload that excludes it again while it waits closes it.
    reload(&mut rig, "");
    assert_eq!(rig.state("event20"), Some(DeviceState::Left));
    let ops = rig.take();
    assert!(ops.contains(&Op::Close(id)), "{ops:?}");
    assert!(!ops.contains(&Op::Remove(id)), "{ops:?}");
}

#[test]
fn a_retype_while_it_waits_reaches_the_engine_with_the_grab() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event3", laptop_keyboard())],
        ..RigOptions::default()
    });
    rig.outcome("event3", &[Outcome::Held]);
    rig.daemon.start().unwrap();
    let pc = rig.id("event3");
    rig.take();
    rig.control(Control::Setting(
        Setting::KbtypeOverride,
        SettingValue::Choice("chromebook"),
    ));
    assert!(!added(&rig.take(), pc), "not told before the grab");
    rig.msg(DeviceMsg::Grabbed {
        dev: pc,
        serial: 1,
        leds: None,
    });
    let ops = rig.take();
    assert!(added(&ops, pc), "{ops:?}");
    let r = rig.daemon.records().iter().find(|r| r.id == pc).unwrap();
    let kb = r.kbtype.as_ref().map(|(k, _)| *k);
    assert_eq!(kb, Some(cabbie_config::KbType::Chromebook));
}
