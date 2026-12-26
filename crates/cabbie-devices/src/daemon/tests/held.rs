//! A keyboard opened with a key or button down is not grabbed until
//! everything on it is released (R-X-B-1): until its reader reports the
//! grab, the engine never hears of it and nothing it sends is acted on.

use super::lifecycle::desk;
use super::*;

const BTN_LEFT: u16 = 0x110;

/// The desk, with the Apple keyboard (event4) opened held.
fn held_apple() -> Rig {
    let mut rig = Rig::new(desk());
    rig.outcome("event4", &[Outcome::Held]);
    rig.daemon.start().unwrap();
    rig
}

fn awaiting(serial: u64) -> Option<DeviceState> {
    Some(DeviceState::AwaitingRelease { serial })
}

fn grabbed(dev: DeviceId, serial: u64, leds: Option<Leds>) -> DeviceMsg {
    DeviceMsg::Grabbed { dev, serial, leds }
}

fn engine_ops(ops: &[Op]) -> Vec<Op> {
    ops.iter()
        .filter(|o| matches!(o, Op::Add(..) | Op::Remove(_) | Op::Key(..)))
        .cloned()
        .collect()
}

#[test]
fn start_does_not_wait_for_a_held_keyboard_or_tell_the_engine_of_it() {
    let rig = held_apple();
    let apple = rig.id("event4");
    assert_eq!(rig.state("event4"), awaiting(1));
    // The others are open as usual.
    assert_eq!(rig.state("event3"), Some(DeviceState::Grabbed));
    assert_eq!(rig.state("event9"), Some(DeviceState::Grabbed));
    assert_eq!(rig.state("event5"), Some(DeviceState::Watched));
    let ops = rig.take();
    assert!(ops.contains(&Op::Open("event4".into(), apple, keyboard())));
    assert!(
        !ops.iter()
            .any(|o| matches!(o, Op::Add(d, _) if *d == apple)),
        "{ops:?}"
    );
    let record = rig.daemon.records().iter().find(|r| r.id == apple).unwrap();
    assert!(record.is_open(), "its reader runs");
}

fn keyboard() -> Kind {
    Kind::Keyboard {
        forward_pointer: false,
    }
}

#[test]
fn nothing_it_sends_is_acted_on_until_the_grab() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    // The desktop has these: the release of the key that was down, and
    // anything typed before the grab.
    rig.msg(k(apple, "A", 0));
    rig.msg(k(apple, "B", 1));
    rig.msg(k(apple, "B", 0));
    assert_eq!(rig.take(), []);
}

#[test]
fn the_grab_adds_it_to_the_engine_as_if_grabbed_at_once() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.daemon
        .set_observer(Box::new(FakeObserver(rig.log.clone())));
    rig.take();
    let leds = Leds {
        numlock: false,
        capslock: true,
    };
    rig.msg(grabbed(apple, 1, Some(leds)));
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
    let ops = rig.take();
    assert!(
        ops.iter()
            .any(|o| matches!(o, Op::Add(d, _) if *d == apple)),
        "{ops:?}"
    );
    // Its Caps Lock LED seeds the lock, as at an open.
    assert!(ops.contains(&Op::Locks(None, Some(true))), "{ops:?}");
    assert!(matches!(ops.last(), Some(Op::Observed(true, _))), "{ops:?}");
    // From now on its keys reach the engine.
    rig.msg(k(apple, "A", 1));
    assert_eq!(engine_ops(&rig.take()), [Op::Key(key("A").code(), 1)]);
    // A second report changes nothing.
    rig.msg(grabbed(apple, 1, None));
    assert_eq!(engine_ops(&rig.take()), []);
}

#[test]
fn a_held_combo_receiver_forwards_nothing_until_the_grab() {
    let mut rig = Rig::new(desk());
    rig.outcome("event9", &[Outcome::Held]);
    rig.daemon.start().unwrap();
    let combo = rig.id("event9");
    rig.take();
    let frame = [RawEvent {
        kind: 1,
        code: BTN_LEFT,
        value: 0,
    }];
    let release = DeviceMsg::Pointer {
        dev: combo,
        frame: Frame::try_from(&frame[..]).unwrap(),
    };
    // The button's release is the desktop's: not forwarded.
    rig.msg(release.clone());
    assert_eq!(rig.take(), []);
    rig.msg(grabbed(combo, 1, None));
    assert_eq!(rig.state("event9"), Some(DeviceState::Grabbed));
    rig.take();
    rig.msg(release);
    assert!(rig.take().contains(&Op::Pointer(frame.to_vec())));
}

#[test]
fn disabling_while_it_waits_stops_its_reader_and_ignores_a_late_grab() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    rig.control(Control::SetEnabled(false));
    let ops = rig.take();
    assert!(ops.contains(&Op::Close(apple)), "{ops:?}");
    assert!(!ops.contains(&Op::Remove(apple)), "the engine never had it");
    assert_eq!(rig.state("event4"), Some(DeviceState::Disabled));
    // The reader's report, sent before it was stopped, arrives late.
    rig.msg(grabbed(apple, 1, None));
    assert_eq!(rig.state("event4"), Some(DeviceState::Disabled));
    assert_eq!(engine_ops(&rig.take()), []);
    // Enabled with the key still down, it waits again, under a new serial:
    // the old report does not count for the new reader.
    rig.outcome("event4", &[Outcome::Held]);
    rig.control(Control::SetEnabled(true));
    assert_eq!(rig.state("event4"), awaiting(2));
    rig.msg(grabbed(apple, 1, None));
    assert_eq!(rig.state("event4"), awaiting(2));
    rig.msg(grabbed(apple, 2, None));
    assert_eq!(rig.state("event4"), Some(DeviceState::Grabbed));
}

#[test]
fn removing_or_losing_it_while_it_waits_closes_it_without_the_engine() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    rig.msg(DeviceMsg::Removed {
        event: "event4".into(),
    });
    let ops = rig.take();
    assert_eq!(engine_ops(&ops), []);
    assert!(ops.contains(&Op::Close(apple)), "{ops:?}");
    assert_eq!(rig.state("event4"), None);
    rig.msg(grabbed(apple, 1, None));
    assert_eq!(engine_ops(&rig.take()), []);

    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    rig.msg(DeviceMsg::Gone {
        dev: apple,
        error: "No such device".into(),
    });
    let ops = rig.take();
    assert_eq!(engine_ops(&ops), []);
    assert!(ops.contains(&Op::Close(apple)), "{ops:?}");
    assert_eq!(
        rig.state("event4"),
        Some(DeviceState::Failed("No such device".into()))
    );
}

#[test]
fn shutting_down_while_it_waits_closes_it() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    rig.daemon.shutdown();
    let ops = rig.take();
    assert!(ops.contains(&Op::Close(apple)), "{ops:?}");
    assert!(!ops.contains(&Op::Remove(apple)), "{ops:?}");
    assert_eq!(ops.last(), Some(&Op::ReleaseAll));
}

#[test]
fn a_grab_another_program_beat_cabbie_to_is_busy() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    rig.msg(DeviceMsg::GrabFailed {
        dev: apple,
        serial: 1,
        busy: true,
        error: "Device or resource busy".into(),
    });
    assert_eq!(rig.state("event4"), Some(DeviceState::Busy));
    let ops = rig.take();
    assert!(ops.contains(&Op::Close(apple)), "{ops:?}");
    assert_eq!(engine_ops(&ops), []);
    // As for a busy open: not retried until it is replugged.
    rig.msg(DeviceMsg::Appeared {
        event: "event4".into(),
    });
    assert_eq!(rig.state("event4"), Some(DeviceState::Busy));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::Open(..))));
}

#[test]
fn a_grab_that_fails_otherwise_fails_the_device() {
    let mut rig = held_apple();
    let apple = rig.id("event4");
    rig.take();
    // A report for another serial is not this reader's.
    let failed = |serial| DeviceMsg::GrabFailed {
        dev: apple,
        serial,
        busy: false,
        error: "No such device".into(),
    };
    rig.msg(failed(7));
    assert_eq!(rig.state("event4"), awaiting(1));
    rig.msg(failed(1));
    assert_eq!(
        rig.state("event4"),
        Some(DeviceState::Failed("No such device".into()))
    );
    assert!(rig.take().contains(&Op::Close(apple)));
}

#[test]
fn a_grab_report_for_another_device_is_ignored() {
    let mut rig = held_apple();
    let laptop = rig.id("event3");
    rig.take();
    rig.msg(grabbed(laptop, 1, None));
    assert_eq!(rig.state("event4"), awaiting(1));
    assert_eq!(engine_ops(&rig.take()), []);
}
