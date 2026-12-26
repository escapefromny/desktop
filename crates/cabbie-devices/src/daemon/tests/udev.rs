//! A hotplugged node is opened only once udev has finished with it
//! (keys.md, Devices: rules match on `/dev/input/by-id` paths, and exclude
//! wins over include). systemd-udevd applies a new node's mode and group
//! first and adds its by-id links after, then writes its database entry;
//! the permission change is a hotplug cue of its own, so opening on it
//! would grab a device that its by-id path excludes (R-R2-B-1).

use super::*;
use crate::classify::{Class, Reason};
use crate::fixtures::*;

const LINK: &str = "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd";
const EXCLUDE: &str = "[devices]\nexclude = [{ path = \"/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd\" }]\n";

fn rig(settings: &'static str) -> Rig {
    let mut rig = Rig::new(RigOptions {
        settings,
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

fn unlinked() -> DeviceFacts {
    DeviceFacts {
        by_id: Vec::new(),
        ..magic_keyboard()
    }
}

fn link(rig: &Rig, event: &str) {
    let mut devices = rig.devices.lock().unwrap();
    let (_, facts) = devices.iter_mut().find(|(e, _)| e == event).unwrap();
    facts.by_id = vec![LINK.into()];
}

fn appeared(rig: &mut Rig, event: &str) {
    rig.msg(DeviceMsg::Appeared {
        event: event.into(),
    });
}

fn opens(ops: &[Op]) -> usize {
    ops.iter().filter(|o| matches!(o, Op::Open(..))).count()
}

fn waiting(rig: &Rig, event: &str) -> bool {
    matches!(rig.state(event), Some(DeviceState::Waiting { .. }))
}

#[test]
fn an_excluded_device_is_never_opened_before_udev_adds_its_link() {
    let mut rig = rig(EXCLUDE);
    rig.plug("event4", unlinked());
    // The node appears, then udev sets its group (a cue of its own), and
    // only then adds the by-id link and finishes.
    rig.outcome("event4", &[Outcome::Unsettled, Outcome::Unsettled]);
    appeared(&mut rig, "event4");
    assert!(waiting(&rig, "event4"));
    appeared(&mut rig, "event4");
    assert!(waiting(&rig, "event4"), "the permission cue opens nothing");
    assert_eq!(opens(&rig.take()), 0);
    link(&rig, "event4");
    appeared(&mut rig, "event4");
    assert_eq!(rig.state("event4"), Some(DeviceState::Left));
    let r = &rig.daemon.records()[0];
    assert_eq!(r.classified.class, Class::Ignored);
    assert!(matches!(r.classified.reason, Reason::Excluded(_)));
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(opens(&rig.take()), 0, "never opened");
    assert_eq!(rig.daemon.deadline(), None);
}

#[test]
fn a_device_is_opened_on_the_retry_after_udev_has_finished() {
    let mut rig = rig("");
    rig.plug("event4", unlinked());
    rig.outcome("event4", &[Outcome::Unsettled]);
    appeared(&mut rig, "event4");
    assert!(waiting(&rig, "event4"));
    assert_eq!(opens(&rig.take()), 0);
    assert!(rig.daemon.deadline().is_some(), "the retry timer runs");
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert_eq!(opens(&rig.take()), 1);
}

#[test]
fn a_pointer_waits_for_udev_too() {
    let mut rig = rig("");
    rig.plug("event5", mouse());
    rig.outcome("event5", &[Outcome::Unsettled]);
    appeared(&mut rig, "event5");
    assert!(waiting(&rig, "event5"));
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(rig.state("event5"), Some(DeviceState::Watched));
}

#[test]
fn a_node_udev_never_finishes_is_opened_after_the_last_retry() {
    // Never worse than not waiting: after the retries a node udev still
    // has not finished with is opened as it is.
    let mut rig = rig("");
    rig.plug("event4", unlinked());
    rig.outcome("event4", &vec![Outcome::Unsettled; MAX_ATTEMPTS as usize]);
    appeared(&mut rig, "event4");
    for _ in 1..MAX_ATTEMPTS {
        assert!(waiting(&rig, "event4"));
        rig.advance(RETRY_INTERVAL);
        rig.daemon.timers();
    }
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert_eq!(opens(&rig.take()), 1);
}

#[test]
fn a_node_udev_has_not_finished_with_at_start_waits_rather_than_failing() {
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.outcome("event4", &[Outcome::Unsettled]);
    rig.daemon.start().unwrap();
    assert!(waiting(&rig, "event4"));
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}
