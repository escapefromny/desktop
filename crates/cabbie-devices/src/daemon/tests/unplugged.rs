//! A device whose thread reports it unplugged (`POLLERR`/`POLLHUP`,
//! `ENODEV`): removed as if its node's removal had come, whichever comes
//! first, and grabbed again when it comes back (B1 in the cabbie-0.1.1
//! plan).

use log::Level;

use super::lifecycle::desk;
use super::logs::logged;
use super::*;
use crate::fixtures::*;

fn unplugged(dev: DeviceId) -> DeviceMsg {
    DeviceMsg::Unplugged { dev }
}

fn removed(event: &str) -> DeviceMsg {
    DeviceMsg::Removed {
        event: event.into(),
    }
}

fn appeared(event: &str) -> DeviceMsg {
    DeviceMsg::Appeared {
        event: event.into(),
    }
}

#[test]
fn an_unplugged_keyboard_releases_its_keys_and_is_removed() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    rig.daemon
        .set_observer(Box::new(FakeObserver(rig.log.clone())));
    let records = rig.daemon.records().len();
    let kb = rig.id("event4");
    rig.msg(k(kb, "LEFTMETA", 1));
    rig.msg(k(kb, "C", 1));
    rig.take();
    let lines = logged(|| {
        rig.msg(unplugged(kb));
    });
    assert_eq!(
        rig.take(),
        [
            Op::Remove(kb),
            Op::Key(key("LEFTMETA").code(), 0),
            Op::Key(key("C").code(), 0),
            Op::Close(kb),
            // `Status` hears of it, without the keyboard.
            Op::Observed(true, records - 1),
        ]
    );
    assert_eq!(rig.state("event4"), None);
    assert!(
        lines.contains(&(
            Level::Info,
            "Apple Inc. Magic Keyboard (event4) removed".into()
        )),
        "{lines:?}"
    );
    // Its node's removal follows, and finds nothing; so does a late
    // report from its thread.
    rig.msg(removed("event4"));
    rig.msg(unplugged(kb));
    assert_eq!(
        rig.take(),
        [
            Op::Observed(true, records - 1),
            Op::Observed(true, records - 1)
        ]
    );
}

#[test]
fn the_node_removed_first_leaves_the_thread_report_nothing_to_do() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.take();
    rig.msg(removed("event4"));
    assert_eq!(
        rig.take(),
        [Op::Remove(kb), Op::Key(key("A").code(), 0), Op::Close(kb)]
    );
    rig.msg(unplugged(kb));
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event4"), None);
}

#[test]
fn a_keyboard_plugged_in_again_is_grabbed_again_under_a_new_id() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.unplug("event4");
    rig.msg(unplugged(kb));
    rig.take();
    // The same keyboard on the same node, with the same facts.
    rig.plug("event4", magic_keyboard());
    rig.msg(appeared("event4"));
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    let again = rig.id("event4");
    assert_ne!(again, kb);
    let ops = rig.take();
    assert!(
        ops.iter()
            .any(|o| matches!(o, Op::Open(e, id, _) if e == "event4" && *id == again)),
        "{ops:?}"
    );
    assert!(
        ops.iter()
            .any(|o| matches!(o, Op::Add(id, _) if *id == again)),
        "{ops:?}"
    );
    // Its node's late removal, for the old device, does not reach the
    // new one, nor does the old thread's report.
    rig.msg(unplugged(kb));
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    // Keys from it are typed.
    rig.msg(k(again, "A", 1));
    assert!(rig.take().contains(&Op::Key(key("A").code(), 1)));
}

#[test]
fn a_keyboard_plugged_in_again_with_a_key_down_waits_for_the_release() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.unplug("event4");
    rig.msg(unplugged(kb));
    rig.plug("event4", magic_keyboard());
    rig.outcome("event4", &[Outcome::Held]);
    rig.msg(appeared("event4"));
    let again = rig.id("event4");
    let Some(DeviceState::AwaitingRelease { serial }) = rig.state("event4") else {
        panic!("{:?}", rig.state("event4"));
    };
    rig.take();
    rig.msg(DeviceMsg::Grabbed {
        dev: again,
        serial,
        leds: None,
    });
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    assert!(
        rig.take()
            .iter()
            .any(|o| matches!(o, Op::Add(id, _) if *id == again))
    );
}

#[test]
fn an_unplugged_keyboard_awaiting_release_is_removed_without_the_engine() {
    let mut rig = Rig::new(desk());
    rig.outcome("event4", &[Outcome::Held]);
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    assert!(matches!(
        rig.state("event4"),
        Some(DeviceState::AwaitingRelease { .. })
    ));
    rig.take();
    rig.msg(unplugged(kb));
    assert_eq!(rig.take(), [Op::Close(kb)]);
    assert_eq!(rig.state("event4"), None);
}

#[test]
fn an_unplugged_pointer_is_removed() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let m = rig.id("event5");
    rig.take();
    rig.msg(unplugged(m));
    assert_eq!(rig.take(), [Op::Close(m)]);
    assert_eq!(rig.state("event5"), None);
}

#[test]
fn a_report_for_a_device_with_no_thread_does_nothing() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    // Disabled: its thread was stopped, and a late report must not
    // forget a device that is still there.
    let kb = rig.id("event4");
    rig.control(Control::SetEnabled(false));
    rig.take();
    rig.msg(unplugged(kb));
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event4"), Some(DeviceState::Disabled));
    // Left alone (the power button) or unknown: nothing either.
    let power = rig.id("event2");
    rig.msg(unplugged(power));
    rig.msg(unplugged(DeviceId(999)));
    assert_eq!(rig.take(), []);
    assert_eq!(rig.state("event2"), Some(DeviceState::Left));
}

#[test]
fn shutdown_after_an_unplug_does_not_close_it_again() {
    let mut rig = Rig::new(desk());
    rig.daemon.start().unwrap();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.msg(unplugged(kb));
    rig.take();
    rig.daemon.shutdown();
    let ops = rig.take();
    assert!(!ops.contains(&Op::Close(kb)), "{ops:?}");
    assert!(!ops.contains(&Op::Remove(kb)), "{ops:?}");
    // The other three open devices are closed; A was released already.
    assert_eq!(ops.iter().filter(|o| matches!(o, Op::Close(_))).count(), 3);
    assert!(!ops.contains(&Op::Key(key("A").code(), 0)), "{ops:?}");
    assert_eq!(ops.last(), Some(&Op::ReleaseAll));
}
