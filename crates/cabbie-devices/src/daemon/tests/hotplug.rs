//! Unplugging, device threads stopping, disabling and shutting down.

use super::lifecycle::desk;
use super::*;
use crate::fixtures::*;

#[test]
fn unplugging_mid_chord_releases_what_the_device_held() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.msg(k(kb, "LEFTMETA", 1));
    rig.msg(k(kb, "C", 1));
    rig.take();
    rig.msg(DeviceMsg::Removed {
        event: "event4".into(),
    });
    let ops = rig.take();
    assert_eq!(
        ops,
        [
            Op::Remove(kb),
            Op::Key(key("LEFTMETA").code(), 0),
            Op::Key(key("C").code(), 0),
            Op::Close(kb),
        ]
    );
    assert_eq!(rig.state("event4"), None);
}

#[test]
fn a_device_thread_that_stops_releases_its_keys() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let kb = rig.id("event3");
    rig.msg(k(kb, "A", 1));
    rig.take();
    rig.msg(DeviceMsg::Gone {
        dev: kb,
        error: "No such device".into(),
    });
    assert_eq!(
        rig.take(),
        [Op::Remove(kb), Op::Key(key("A").code(), 0), Op::Close(kb)]
    );
    assert_eq!(
        rig.state("event3"),
        Some(DeviceState::Failed("No such device".into()))
    );
    // A second report for the same device does nothing.
    rig.msg(DeviceMsg::Gone {
        dev: kb,
        error: "x".into(),
    });
    assert_eq!(rig.take(), []);
}

#[test]
fn removing_a_watched_pointer_closes_it_without_the_engine() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let m = rig.id("event5");
    rig.take();
    rig.msg(DeviceMsg::Removed {
        event: "event5".into(),
    });
    assert_eq!(rig.take(), [Op::Close(m)]);
    // Removing something unknown is harmless.
    rig.msg(DeviceMsg::Removed {
        event: "event99".into(),
    });
    assert_eq!(rig.take(), []);
}

#[test]
fn disabling_releases_grabs_and_keys_and_enabling_grabs_again() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let (laptop, apple, combo, m) = (
        rig.id("event3"),
        rig.id("event4"),
        rig.id("event9"),
        rig.id("event5"),
    );
    rig.msg(k(apple, "LEFTSHIFT", 1));
    rig.take();
    rig.control(Control::SetEnabled(false));
    assert!(!rig.daemon.is_enabled());
    let ops = rig.take();
    assert!(
        ops.contains(&Op::Key(key("LEFTSHIFT").code(), 0)),
        "{ops:?}"
    );
    for id in [laptop, apple, combo] {
        assert!(ops.contains(&Op::Close(id)), "{id:?}: {ops:?}");
    }
    assert!(!ops.contains(&Op::Close(m)), "pointers stay watched");
    assert_eq!(ops.last(), Some(&Op::ReleaseAll));
    assert_eq!(rig.state("event4"), Some(DeviceState::Disabled));
    // Keys that were in flight are dropped.
    rig.msg(k(apple, "A", 1));
    assert_eq!(rig.take(), []);
    // A keyboard plugged in while disabled waits.
    rig.plug(
        "event40",
        DeviceFacts {
            node: "/dev/input/event40".into(),
            ..keychron(true)
        },
    );
    rig.msg(DeviceMsg::Appeared {
        event: "event40".into(),
    });
    assert_eq!(rig.state("event40"), Some(DeviceState::Disabled));
    // Disabling twice does nothing.
    rig.control(Control::SetEnabled(false));
    assert_eq!(rig.take(), []);
    rig.control(Control::SetEnabled(true));
    for e in ["event3", "event4", "event9", "event40"] {
        assert_eq!(rig.state(e), Some(DeviceState::Grabbed), "{e}");
    }
    assert_eq!(rig.state("event5"), Some(DeviceState::Watched));
}

#[test]
fn shutdown_releases_everything_and_closes_every_device() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let apple = rig.id("event4");
    rig.msg(k(apple, "LEFTMETA", 1));
    rig.take();
    assert_eq!(
        rig.control(Control::Shutdown("SIGTERM".into())),
        Some("SIGTERM".into())
    );
    rig.daemon.shutdown();
    let ops = rig.take();
    assert!(ops.contains(&Op::Key(key("LEFTMETA").code(), 0)));
    assert_eq!(ops.iter().filter(|o| matches!(o, Op::Close(_))).count(), 4);
    assert_eq!(ops.last(), Some(&Op::ReleaseAll));
}
