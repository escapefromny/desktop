//! Releasing the pointer buttons forwarded for a combo receiver when it
//! is closed: only its own, and only those no other receiver holds
//! (R-R1-B-4, R-X-B-2).

use std::io;

use super::lifecycle::desk;
use super::*;
use crate::fixtures::*;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;

fn btn(code: u16, value: i32) -> RawEvent {
    RawEvent {
        kind: 1,
        code,
        value,
    }
}

/// A forwarded frame of button events from `dev`.
fn buttons(dev: DeviceId, events: &[(u16, i32)]) -> DeviceMsg {
    let frame: Vec<RawEvent> = events.iter().map(|&(c, v)| btn(c, v)).collect();
    DeviceMsg::Pointer {
        dev,
        frame: Frame::try_from(&frame[..]).unwrap(),
    }
}

/// What the output pointer is sent to release `codes`.
fn released(codes: &[u16]) -> Op {
    Op::Pointer(codes.iter().map(|&c| btn(c, 0)).collect())
}

fn gone(dev: DeviceId) -> DeviceMsg {
    DeviceMsg::Gone {
        dev,
        error: "No such device".into(),
    }
}

fn started(opts: RigOptions) -> Rig {
    let mut rig = Rig::new(opts);
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

/// Two combo receivers and a keyboard.
fn two_receivers() -> Rig {
    let mut second = combo_receiver();
    second.name = "Second Receiver".into();
    second.phys = "usb-0000:00:14.0-3/input0".into();
    started(RigOptions {
        devices: vec![
            ("event4", magic_keyboard()),
            ("event9", combo_receiver()),
            ("event10", second),
        ],
        ..RigOptions::default()
    })
}

#[test]
fn closing_a_combo_receiver_releases_the_buttons_it_forwarded() {
    let mut rig = started(desk());
    let combo = rig.id("event9");
    rig.msg(buttons(combo, &[(BTN_LEFT, 1)]));
    rig.take();
    rig.msg(gone(combo));
    // After the reader stops, so no late frame presses a button again.
    assert_eq!(
        rig.take(),
        [Op::Remove(combo), Op::Close(combo), released(&[BTN_LEFT])]
    );
}

#[test]
fn a_button_released_already_is_not_released_again() {
    let mut rig = started(desk());
    let combo = rig.id("event9");
    rig.msg(buttons(combo, &[(BTN_LEFT, 1), (BTN_RIGHT, 1)]));
    rig.msg(buttons(combo, &[(BTN_LEFT, 0)]));
    rig.take();
    rig.msg(gone(combo));
    assert_eq!(
        rig.take(),
        [Op::Remove(combo), Op::Close(combo), released(&[BTN_RIGHT])]
    );
    // Nothing held: closing writes nothing to the pointer.
    let mut rig = started(desk());
    let combo = rig.id("event9");
    rig.msg(buttons(combo, &[(BTN_LEFT, 1)]));
    rig.msg(buttons(combo, &[(BTN_LEFT, 0)]));
    rig.take();
    rig.msg(gone(combo));
    assert_eq!(rig.take(), [Op::Remove(combo), Op::Close(combo)]);
}

#[test]
fn closing_a_plain_keyboard_or_a_pointer_leaves_the_buttons_alone() {
    let mut rig = started(desk());
    let (kb, m, combo) = (rig.id("event4"), rig.id("event5"), rig.id("event9"));
    rig.msg(buttons(combo, &[(BTN_LEFT, 1)]));
    rig.take();
    rig.msg(gone(kb));
    rig.msg(DeviceMsg::Removed {
        event: "event5".into(),
    });
    assert_eq!(rig.take(), [Op::Remove(kb), Op::Close(kb), Op::Close(m)]);
}

#[test]
fn disabling_and_removing_release_a_combo_receivers_buttons() {
    let mut rig = started(desk());
    let combo = rig.id("event9");
    rig.msg(buttons(combo, &[(BTN_LEFT, 1)]));
    rig.take();
    rig.control(Control::SetEnabled(false));
    let ops = rig.take();
    let close = ops.iter().position(|o| *o == Op::Close(combo)).unwrap();
    assert_eq!(ops.get(close + 1), Some(&released(&[BTN_LEFT])), "{ops:?}");
    assert_eq!(ops.last(), Some(&Op::ReleaseAll), "{ops:?}");
    // A disabled combo receiver is not open: removing it releases nothing.
    rig.msg(DeviceMsg::Removed {
        event: "event9".into(),
    });
    assert_eq!(rig.take(), []);
    // Removed while grabbed, it does.
    let mut rig = started(desk());
    let combo = rig.id("event9");
    rig.msg(buttons(combo, &[(BTN_RIGHT, 1)]));
    rig.take();
    rig.msg(DeviceMsg::Removed {
        event: "event9".into(),
    });
    assert_eq!(
        rig.take(),
        [Op::Remove(combo), Op::Close(combo), released(&[BTN_RIGHT])]
    );
}

#[test]
fn closing_one_receiver_keeps_a_button_another_still_holds() {
    let mut rig = two_receivers();
    let (a, b) = (rig.id("event9"), rig.id("event10"));
    // A holds both buttons; B drags with the left one.
    rig.msg(buttons(a, &[(BTN_LEFT, 1), (BTN_RIGHT, 1)]));
    rig.msg(buttons(b, &[(BTN_LEFT, 1)]));
    rig.take();
    rig.msg(gone(a));
    // Only A's right button: B's drag goes on.
    assert_eq!(
        rig.take(),
        [Op::Remove(a), Op::Close(a), released(&[BTN_RIGHT])]
    );
    // B's own release still reaches the pointer, and closing B then has
    // nothing left to release.
    rig.msg(buttons(b, &[(BTN_LEFT, 0)]));
    assert!(rig.take().contains(&Op::Pointer(vec![btn(BTN_LEFT, 0)])));
    rig.msg(gone(b));
    assert_eq!(rig.take(), [Op::Remove(b), Op::Close(b)]);
}

#[test]
fn a_button_the_other_receiver_let_go_of_is_released_with_its_holder() {
    let mut rig = two_receivers();
    let (a, b) = (rig.id("event9"), rig.id("event10"));
    rig.msg(buttons(a, &[(BTN_LEFT, 1)]));
    rig.msg(buttons(b, &[(BTN_LEFT, 1)]));
    rig.msg(buttons(b, &[(BTN_LEFT, 0)]));
    rig.take();
    // B no longer holds it; A does, so A's close releases it.
    rig.msg(DeviceMsg::Removed {
        event: "event9".into(),
    });
    assert_eq!(
        rig.take(),
        [Op::Remove(a), Op::Close(a), released(&[BTN_LEFT])]
    );
    // Disabling closes both: each releases what it alone holds.
    let mut rig = two_receivers();
    let (a, b) = (rig.id("event9"), rig.id("event10"));
    rig.msg(buttons(a, &[(BTN_LEFT, 1)]));
    rig.msg(buttons(b, &[(BTN_LEFT, 1), (BTN_RIGHT, 1)]));
    let order: Vec<DeviceId> = rig.daemon.records().iter().map(|r| r.id).collect();
    assert!(order.iter().position(|&d| d == a) < order.iter().position(|&d| d == b));
    rig.take();
    rig.control(Control::SetEnabled(false));
    let pointer: Vec<Op> = rig
        .take()
        .into_iter()
        .filter(|o| matches!(o, Op::Pointer(_)))
        .collect();
    // A's left is B's too; B, closed last, releases both of its own.
    assert_eq!(pointer, [released(&[BTN_LEFT, BTN_RIGHT])]);
}

/// A sink whose pointer writes fail.
struct NoPointer;

impl Sink for NoPointer {
    fn key(&mut self, _code: u16, _value: i32) -> io::Result<()> {
        Ok(())
    }
    fn pointer(&mut self, _events: &[RawEvent]) -> io::Result<()> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn release_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_press_the_pointer_did_not_take_is_not_released() {
    let mut rig = started(desk());
    let combo = rig.id("event9");
    rig.daemon.parts.sink = Box::new(NoPointer);
    rig.msg(buttons(combo, &[(BTN_LEFT, 1)]));
    rig.daemon.parts.sink = Box::new(FakeSink(rig.log.clone()));
    rig.take();
    rig.msg(gone(combo));
    assert_eq!(rig.take(), [Op::Remove(combo), Op::Close(combo)]);
}
