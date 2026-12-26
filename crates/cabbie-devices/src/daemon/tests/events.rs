//! Keys, pointers, LEDs, timers and the loop.

use std::sync::mpsc;

use super::*;
use crate::fixtures::*;

fn one_keyboard() -> Rig {
    let mut rig = Rig::new(RigOptions {
        devices: vec![
            ("event4", magic_keyboard()),
            ("event5", mouse()),
            ("event9", combo_receiver()),
        ],
        leds: Some(Leds {
            numlock: true,
            capslock: false,
        }),
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig
}

#[test]
fn keys_go_through_the_engine_to_the_sink() {
    let mut rig = one_keyboard();
    let kb = rig.id("event4");
    rig.msg(k(kb, "A", 1));
    rig.msg(k(kb, "A", 2));
    rig.msg(k(kb, "A", 0));
    let a = key("A").code();
    assert_eq!(rig.take(), [Op::Key(a, 1), Op::Key(a, 2), Op::Key(a, 0)]);
}

#[test]
fn unknown_codes_values_and_devices_are_dropped() {
    let mut rig = one_keyboard();
    let kb = rig.id("event4");
    rig.msg(DeviceMsg::Key {
        dev: kb,
        code: 0x110,
        value: 1,
    }); // BTN_LEFT: not a key
    rig.msg(DeviceMsg::Key {
        dev: kb,
        code: key("A").code(),
        value: 7,
    });
    rig.msg(k(rig.id("event5"), "A", 1)); // a watched pointer
    rig.msg(k(DeviceId(999), "A", 1));
    assert_eq!(rig.take(), []);
}

#[test]
fn combo_receiver_pointer_frames_are_forwarded_and_count_as_activity() {
    let mut rig = one_keyboard();
    let frame = vec![
        RawEvent {
            kind: 2,
            code: 0,
            value: 4,
        },
        RawEvent {
            kind: 1,
            code: 0x110,
            value: 1,
        },
    ];
    rig.msg(DeviceMsg::Pointer {
        dev: rig.id("event9"),
        frame: Frame::try_from(&frame[..]).unwrap(),
    });
    // Activity first, so a modifier it resumes is out before the click.
    assert_eq!(
        rig.take(),
        [Op::Activity(Button), Op::Pointer(frame.clone())]
    );
    // Not from a grabbed device: dropped.
    rig.msg(DeviceMsg::Pointer {
        dev: rig.id("event5"),
        frame: Frame::try_from(&frame[..]).unwrap(),
    });
    assert_eq!(rig.take(), []);
}

#[test]
fn pointer_activity_reaches_the_engine() {
    let mut rig = one_keyboard();
    rig.msg(DeviceMsg::Activity {
        dev: rig.id("event5"),
        kind: Motion,
    });
    assert_eq!(rig.take(), [Op::Activity(Motion)]);
}

#[test]
fn the_first_keyboard_sets_the_locks_and_later_ones_follow() {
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
    assert!(rig.take().contains(&Op::Locks(Some(true), Some(false))));
    rig.plug("event3", combo_receiver());
    rig.msg(DeviceMsg::Appeared {
        event: "event3".into(),
    });
    let ops = rig.take();
    assert!(
        ops.contains(&Op::Leds(
            rig.id("event3"),
            Leds {
                numlock: true,
                capslock: false
            }
        )),
        "{ops:?}"
    );
    assert!(!ops.iter().any(|o| matches!(o, Op::Locks(..))));
}

#[test]
fn lock_presses_toggle_the_engine_locks_and_every_keyboard_led() {
    let mut rig = one_keyboard();
    let (kb, combo) = (rig.id("event4"), rig.id("event9"));
    rig.msg(k(kb, "CAPSLOCK", 1));
    let on = Leds {
        numlock: true,
        capslock: true,
    };
    assert_eq!(
        rig.take(),
        [
            Op::Key(key("CAPSLOCK").code(), 1),
            Op::Locks(Some(true), Some(true)),
            Op::LocksChanged(
                Some(Leds {
                    numlock: true,
                    capslock: false
                }),
                on
            ),
            Op::Leds(kb, on),
            Op::Leds(combo, on)
        ]
    );
    rig.msg(k(kb, "CAPSLOCK", 0));
    rig.msg(k(kb, "CAPSLOCK", 2));
    assert!(!rig.take().iter().any(|o| matches!(o, Op::Locks(..))));
    rig.msg(k(kb, "NUMLOCK", 1));
    assert!(rig.take().contains(&Op::Locks(Some(false), Some(true))));
}

#[test]
fn locks_stay_unknown_when_no_keyboard_reported_leds() {
    // R-R1-B-6: cabbie does not know whether the desktop has Num Lock on,
    // so a press cannot say what it turned it to. Nothing is guessed:
    // the engine is not told a value and nothing is notified.
    let mut rig = Rig::new(RigOptions {
        devices: vec![("event4", magic_keyboard())],
        ..RigOptions::default()
    });
    rig.daemon.start().unwrap();
    rig.take();
    rig.msg(k(rig.id("event4"), "NUMLOCK", 1));
    let ops = rig.take();
    assert!(ops.contains(&Op::Key(key("NUMLOCK").code(), 1)), "{ops:?}");
    assert!(
        !ops.iter()
            .any(|o| matches!(o, Op::Locks(..) | Op::LocksChanged(..) | Op::Leds(..))),
        "{ops:?}"
    );
}

#[test]
fn engine_deadlines_drive_ticks() {
    let mut rig = one_keyboard();
    let t0 = *rig.now.lock().unwrap();
    let deadline = t0 + Duration::from_millis(250);
    let esc = OutEvent::Key {
        key: Key::ESC,
        value: KeyValue::Press,
        source: Source::Passthrough,
    };
    rig.daemon.engine_mut().deadline = Some(deadline);
    rig.daemon.engine_mut().on_tick = vec![esc];
    assert_eq!(rig.daemon.deadline(), Some(deadline));
    rig.daemon.timers();
    assert_eq!(rig.take(), []);
    rig.advance(Duration::from_millis(250));
    rig.daemon.timers();
    assert_eq!(rig.take(), [Op::Tick, Op::Key(Key::ESC.code(), 1)]);
    assert_eq!(rig.daemon.deadline(), None);
}

#[test]
fn control_run_executes_on_the_engine_and_its_output_goes_out() {
    let mut rig = one_keyboard();
    rig.control(Control::Run(Box::new(
        |engine: &mut FakeEngine, out: &mut Vec<OutEvent>| {
            engine.deadline = None;
            out.push(OutEvent::Key {
                key: Key::ESC,
                value: KeyValue::Press,
                source: Source::Passthrough,
            });
        },
    )));
    assert_eq!(rig.take(), [Op::Key(Key::ESC.code(), 1)]);
}

#[test]
fn run_handles_messages_until_shutdown_then_releases() {
    let mut rig = one_keyboard();
    let kb = rig.id("event4");
    let (tx, rx) = mpsc::channel();
    tx.send(Event::Device(k(kb, "LEFTMETA", 1))).unwrap();
    tx.send(Event::Control(Control::Shutdown("SIGINT".into())))
        .unwrap();
    tx.send(Event::Device(k(kb, "A", 1))).unwrap();
    assert_eq!(rig.daemon.run(&rx), "SIGINT");
    let ops = rig.take();
    let meta = key("LEFTMETA").code();
    assert_eq!(ops[0], Op::Key(meta, 1));
    assert!(ops.contains(&Op::Key(meta, 0)), "{ops:?}");
    assert!(!ops.contains(&Op::Key(key("A").code(), 1)));
    assert_eq!(ops.last(), Some(&Op::ReleaseAll));
}

#[test]
fn run_stops_when_every_sender_is_gone() {
    let mut rig = one_keyboard();
    let (tx, rx) = mpsc::channel::<Event<FakeEngine>>();
    drop(tx);
    assert_eq!(rig.daemon.run(&rx), "every sender is gone");
    assert_eq!(rig.take().last(), Some(&Op::ReleaseAll));
}

#[test]
fn run_ticks_a_deadline_that_is_already_due() {
    let mut rig = one_keyboard();
    let now = *rig.now.lock().unwrap();
    rig.daemon.engine_mut().deadline = Some(now);
    let (tx, rx) = mpsc::channel();
    tx.send(Event::Control(Control::Shutdown("done".into())))
        .unwrap();
    // The deadline is due before the first message is read.
    assert_eq!(rig.daemon.run(&rx), "done");
    assert!(rig.take().contains(&Op::Tick));
}

#[test]
fn notifier_delivers_until_the_daemon_is_gone() {
    let (tx, rx) = mpsc::channel::<Event<FakeEngine>>();
    let n = notifier(tx);
    assert!(n(DeviceMsg::Removed {
        event: "event1".into()
    }));
    assert!(matches!(
        rx.recv().unwrap(),
        Event::Device(DeviceMsg::Removed { .. })
    ));
    drop(rx);
    assert!(!n(DeviceMsg::Removed {
        event: "event1".into()
    }));
}

#[test]
fn inspect_sees_every_record_and_the_enabled_flag() {
    let mut rig = one_keyboard();
    let (tx, rx) = mpsc::channel();
    rig.control(Control::Inspect(Box::new(move |records, enabled| {
        let states: Vec<(String, DeviceState)> = records
            .iter()
            .map(|r| (r.event.clone(), r.state.clone()))
            .collect();
        tx.send((states, enabled)).unwrap();
    })));
    let (states, enabled) = rx.recv().unwrap();
    assert!(enabled);
    assert_eq!(
        states,
        [
            ("event4".to_owned(), DeviceState::Grabbed),
            ("event5".to_owned(), DeviceState::Watched),
            ("event9".to_owned(), DeviceState::Grabbed),
        ]
    );
}
