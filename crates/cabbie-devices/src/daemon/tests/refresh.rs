//! Facts read again on hotplug cues (keys.md, Devices): udev adds a fresh
//! node's `/dev/input/by-id` links after the node appears, so rules that
//! match on them apply only once the facts are read again.

use super::*;
use crate::classify::{Class, Reason};
use crate::fixtures::*;

const LINK: &str = "/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd";

/// A rig with nothing plugged in and `settings` as its config.
fn rig(settings: &'static str) -> Rig {
    let mut rig = Rig::new(RigOptions {
        settings,
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

/// The Magic Keyboard as sysfs shows it before udev has linked it.
fn unlinked() -> DeviceFacts {
    DeviceFacts {
        by_id: Vec::new(),
        ..magic_keyboard()
    }
}

/// udev adds the by-id link: the backend's facts for `event` now have it.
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

const EXCLUDE: &str = "[devices]\nexclude = [{ path = \"/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd\" }]\n";

#[test]
fn a_waiting_device_excluded_by_its_by_id_path_is_not_grabbed() {
    let mut rig = rig(EXCLUDE);
    rig.plug("event4", unlinked());
    rig.outcome("event4", &[Outcome::Permission]);
    appeared(&mut rig, "event4");
    assert!(matches!(
        rig.state("event4"),
        Some(DeviceState::Waiting { .. })
    ));
    assert_eq!(opens(&rig.take()), 1);
    // udev sets the group and adds the link; the attribute change is the cue.
    link(&rig, "event4");
    appeared(&mut rig, "event4");
    assert_eq!(rig.state("event4"), Some(DeviceState::Left));
    let r = &rig.daemon.records()[0];
    assert_eq!(r.classified.class, Class::Ignored);
    assert!(matches!(r.classified.reason, Reason::Excluded(_)));
    assert_eq!(r.facts.by_id, [LINK]);
    assert_eq!(opens(&rig.take()), 0, "never opened again");
}

#[test]
fn the_retry_timer_reads_the_facts_again_too() {
    let mut rig = rig(EXCLUDE);
    rig.plug("event4", unlinked());
    rig.outcome("event4", &[Outcome::Permission]);
    appeared(&mut rig, "event4");
    rig.take();
    link(&rig, "event4");
    rig.advance(RETRY_INTERVAL);
    rig.daemon.timers();
    assert_eq!(rig.state("event4"), Some(DeviceState::Left));
    assert_eq!(opens(&rig.take()), 0);
    assert_eq!(rig.daemon.deadline(), None);
}

/// The fallback: a node opened before its link is there (udev had not
/// finished after every retry, see `udev.rs`) is let go once it is.
#[test]
fn a_grabbed_device_whose_link_appears_later_is_let_go() {
    let mut rig = rig(EXCLUDE);
    rig.plug("event4", unlinked());
    appeared(&mut rig, "event4");
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    let kb = rig.id("event4");
    rig.take();
    // The link shows up after the open; the hotplug watcher reports it as
    // the node appearing again.
    link(&rig, "event4");
    appeared(&mut rig, "event4");
    assert_eq!(rig.take(), [Op::Remove(kb), Op::Close(kb)]);
    assert_eq!(rig.state("event4"), Some(DeviceState::Left));
}

#[test]
fn an_include_by_by_id_path_takes_effect_once_the_link_is_there() {
    let mut rig = rig(
        "[devices]\ninclude = [{ path = \"/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd\" }]\n",
    );
    // A uinput keyboard, linked late.
    let virt = DeviceFacts {
        devpath: "/devices/virtual/input/input44".into(),
        ..unlinked()
    };
    rig.plug("event44", virt);
    appeared(&mut rig, "event44");
    assert_eq!(rig.state("event44"), Some(DeviceState::Left));
    link(&rig, "event44");
    appeared(&mut rig, "event44");
    assert_eq!(rig.state("event44"), Some(DeviceState::Grabbed));
    let r = &rig.daemon.records()[0];
    assert!(matches!(r.classified.reason, Reason::IncludedVirtual(_)));
}

#[test]
fn a_device_override_by_by_id_path_retypes_once_the_link_is_there() {
    let mut rig = rig(
        "[[devices.override]]\npath = \"/dev/input/by-id/usb-Apple_Inc._Magic_Keyboard-event-kbd\"\nkbtype = \"ibm\"\n",
    );
    rig.plug("event4", unlinked());
    appeared(&mut rig, "event4");
    let kb = rig.id("event4");
    let before = rig.daemon.records()[0].kbtype.clone().unwrap().0;
    assert_ne!(before, cabbie_config::KbType::Ibm);
    rig.take();
    link(&rig, "event4");
    appeared(&mut rig, "event4");
    let after = rig.daemon.records()[0].kbtype.clone().unwrap().0;
    assert_eq!(after, cabbie_config::KbType::Ibm);
    // Retyped without reopening.
    let ops = rig.take();
    assert!(
        matches!(ops.as_slice(), [Op::Add(id, _)] if *id == kb),
        "{ops:?}"
    );
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn unchanged_or_unreadable_facts_change_nothing() {
    let mut rig = rig(EXCLUDE);
    rig.plug("event4", unlinked());
    appeared(&mut rig, "event4");
    rig.take();
    // An attribute change with the same facts: nothing to do.
    appeared(&mut rig, "event4");
    assert_eq!(rig.take(), []);
    // A node whose sysfs attributes can no longer be read keeps its record.
    rig.unplug("event4");
    appeared(&mut rig, "event4");
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn a_waiting_device_with_unreadable_facts_is_still_retried() {
    let mut rig = rig("");
    rig.plug("event4", unlinked());
    rig.outcome("event4", &[Outcome::Permission]);
    appeared(&mut rig, "event4");
    rig.take();
    rig.unplug("event4");
    appeared(&mut rig, "event4");
    assert_eq!(opens(&rig.take()), 1);
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}
