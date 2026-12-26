//! Changes that start inside the daemon (keys.md, Lifecycle): the
//! emergency release, the F15 dump and hotplug, each announced (or not)
//! as dbus-contract.md says.

use cabbie_devices::daemon::{DeviceMsg, Event};

use super::*;

fn rig() -> Rig {
    Rig::start(Options {
        devices: kbd(),
        ..Options::default()
    })
}

#[test]
fn f16_disables_like_set_enabled_false_and_is_announced_once() {
    let mut rig = rig();
    let dev = rig.id("event4");
    let n = rig.count(|rig| {
        rig.key(dev, code("F16"), 1);
        rig.key(dev, code("F16"), 0);
    });
    assert_eq!(n, 1);
    let s = rig.status().engine;
    assert!(!s.enabled);
    assert!(!s.devices[0].grabbed);
    assert!(
        rig.seen.open.lock().unwrap().is_empty(),
        "every grab let go"
    );
    assert!(rig.seen.take_keys().iter().all(|(c, _)| *c != code("F16")));
    assert_eq!(rig.runtime_toml(), None, "the release is not persisted");
    assert!(rig.notes.summaries().is_empty(), "nor notified");
    let n = rig.count(|rig| {
        rig.call("SetEnabled", &(true,)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(rig.status().engine.devices[0].grabbed);
}

#[test]
fn the_f15_dump_goes_to_the_log_only() {
    let mut rig = rig();
    let before = rig.dict();
    let dev = rig.id("event4");
    let n = rig.count(|rig| {
        rig.key(dev, code("F15"), 1);
        rig.key(dev, code("F15"), 0);
    });
    assert_eq!(n, 0, "no signal");
    assert_eq!(rig.dict(), before);
    assert!(rig.notes.summaries().is_empty(), "no notification");
    assert!(rig.seen.take_keys().is_empty(), "F15 is swallowed");
}

#[test]
fn an_unplugged_keyboard_leaves_status_and_is_announced() {
    let mut rig = rig();
    let dev = rig.id("event4");
    let n = rig.count(|rig| {
        let gone = DeviceMsg::Gone {
            dev,
            error: "unplugged".into(),
        };
        rig.tx.send(Event::Device(gone)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(rig.status().engine.devices.iter().all(|d| !d.grabbed));
}

#[test]
fn a_keyboard_that_appears_is_grabbed_and_announced() {
    let mut rig = rig();
    let dev = rig.id("event4");
    let gone = DeviceMsg::Gone {
        dev,
        error: "unplugged".into(),
    };
    // An unplug: the device's thread stops, then its node goes.
    rig.tx.send(Event::Device(gone)).unwrap();
    let removed = DeviceMsg::Removed {
        event: "event4".into(),
    };
    rig.tx.send(Event::Device(removed)).unwrap();
    rig.settle();
    assert!(rig.status().engine.devices.is_empty());
    let n = rig.count(|rig| {
        let back = DeviceMsg::Appeared {
            event: "event4".into(),
        };
        rig.tx.send(Event::Device(back)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(rig.status().engine.devices[0].grabbed);
}
