use super::*;

pub(super) const D: DeviceId = DeviceId(7);
pub(super) const BTN_LEFT: u16 = 0x110;
const KEY_A: u16 = 30;
const EV_MSC: u16 = 0x04;
const EV_LED: u16 = 0x11;

pub(super) fn ev(kind: u16, code: u16, value: i32) -> RawEvent {
    RawEvent { kind, code, value }
}

pub(super) fn syn() -> RawEvent {
    ev(EV_SYN, SYN_REPORT, 0)
}

/// A watched pointer's report of motion.
pub(super) fn moved() -> DeviceMsg {
    DeviceMsg::Activity {
        dev: D,
        kind: PointerActivity::Motion,
    }
}

/// A watched pointer's report of a button press or the wheel.
pub(super) fn clicked() -> DeviceMsg {
    DeviceMsg::Activity {
        dev: D,
        kind: PointerActivity::Button,
    }
}

pub(super) fn run(t: &mut Translator, now: Instant, events: &[RawEvent]) -> Vec<DeviceMsg> {
    let mut out = Vec::new();
    for &e in events {
        t.feed(e, now, &mut out);
    }
    out
}

#[test]
fn buttons() {
    for code in [0x100, BTN_LEFT, 0x117, 0x14a, 0x15f, 0x2c0, 0x2ff] {
        assert!(is_button(code), "{code:#x}");
    }
    for code in [1, KEY_A, 0xff, 0x160, 0x2bf] {
        assert!(!is_button(code), "{code:#x}");
    }
}

#[test]
fn keyboard_keys_go_out_one_by_one() {
    let mut t = Translator::new(
        D,
        Kind::Keyboard {
            forward_pointer: false,
        },
    );
    let now = Instant::now();
    let out = run(
        &mut t,
        now,
        &[
            ev(EV_MSC, 4, 0x70004),
            ev(EV_KEY, KEY_A, 1),
            syn(),
            ev(EV_KEY, KEY_A, 2),
            ev(EV_KEY, KEY_A, 0),
            syn(),
        ],
    );
    assert_eq!(
        out,
        [
            DeviceMsg::Key {
                dev: D,
                code: KEY_A,
                value: 1
            },
            DeviceMsg::Key {
                dev: D,
                code: KEY_A,
                value: 2
            },
            DeviceMsg::Key {
                dev: D,
                code: KEY_A,
                value: 0
            },
        ]
    );
}

#[test]
fn a_plain_keyboard_drops_pointer_events_and_leds() {
    let mut t = Translator::new(
        D,
        Kind::Keyboard {
            forward_pointer: false,
        },
    );
    let out = run(
        &mut t,
        Instant::now(),
        &[
            ev(EV_REL, 0, 3),
            ev(EV_KEY, BTN_LEFT, 1),
            ev(EV_LED, 0, 1),
            syn(),
        ],
    );
    assert_eq!(out, []);
}

#[test]
fn a_combo_receiver_forwards_pointer_frames_unchanged() {
    let mut t = Translator::new(
        D,
        Kind::Keyboard {
            forward_pointer: true,
        },
    );
    let now = Instant::now();
    let frame = [ev(EV_REL, 0, 3), ev(EV_REL, 1, -2), ev(EV_KEY, BTN_LEFT, 1)];
    let mut events = frame.to_vec();
    events.insert(1, ev(EV_KEY, KEY_A, 1));
    events.push(syn());
    events.push(ev(EV_REL, 8, -1));
    events.push(syn());
    events.push(syn()); // an empty frame forwards nothing
    let out = run(&mut t, now, &events);
    assert_eq!(
        out,
        [
            DeviceMsg::Key {
                dev: D,
                code: KEY_A,
                value: 1
            },
            DeviceMsg::Pointer {
                dev: D,
                frame: Frame::try_from(&frame[..]).unwrap()
            },
            DeviceMsg::Pointer {
                dev: D,
                frame: Frame::try_from(&[ev(EV_REL, 8, -1)][..]).unwrap()
            },
        ]
    );
}

#[test]
fn a_dropped_frame_is_forgotten() {
    let mut t = Translator::new(
        D,
        Kind::Keyboard {
            forward_pointer: true,
        },
    );
    let out = run(
        &mut t,
        Instant::now(),
        &[
            ev(EV_REL, 0, 3),
            ev(EV_SYN, SYN_DROPPED, 0),
            syn(),
            ev(EV_REL, 0, 1),
            syn(),
        ],
    );
    assert_eq!(
        out,
        [DeviceMsg::Pointer {
            dev: D,
            frame: Frame::try_from(&[ev(EV_REL, 0, 1)][..]).unwrap()
        }]
    );
}

#[test]
fn pointer_motion_is_reported_at_most_once_per_interval() {
    let mut t = Translator::new(D, Kind::Pointer);
    let t0 = Instant::now();
    let motion = [ev(EV_REL, 0, 1), syn()];
    assert_eq!(run(&mut t, t0, &motion), [moved()]);
    assert_eq!(run(&mut t, t0 + Duration::from_millis(1), &motion), []);
    assert_eq!(run(&mut t, t0 + Duration::from_millis(4), &motion), []);
    assert_eq!(run(&mut t, t0 + ACTIVITY_INTERVAL, &motion), [moved()]);
}

#[test]
fn a_button_press_is_always_reported() {
    let mut t = Translator::new(D, Kind::Pointer);
    let t0 = Instant::now();
    assert_eq!(run(&mut t, t0, &[ev(EV_REL, 0, 1), syn()]).len(), 1);
    let click = [ev(EV_KEY, BTN_LEFT, 1), syn()];
    assert_eq!(run(&mut t, t0, &click), [clicked()]);
    // A release inside the interval is motion-like: rate-limited.
    assert_eq!(run(&mut t, t0, &[ev(EV_KEY, BTN_LEFT, 0), syn()]), []);
}

#[test]
fn touch_and_wheel_count_as_activity() {
    // Touch contact is motion; a stylus button is a button (R-R3-AB-1).
    for (e, want) in [
        (ev(EV_ABS, 0x35, 100), moved()),
        (ev(EV_REL, 8, 1), clicked()),
        (ev(EV_KEY, 0x14a, 1), moved()),
        (ev(EV_KEY, 0x145, 1), moved()),
        (ev(EV_KEY, 0x14b, 1), clicked()),
    ] {
        let mut t = Translator::new(D, Kind::Pointer);
        assert_eq!(run(&mut t, Instant::now(), &[e, syn()]), [want]);
    }
}

#[test]
fn pointer_frames_without_input_are_not_activity() {
    let mut t = Translator::new(D, Kind::Pointer);
    let out = run(&mut t, Instant::now(), &[ev(EV_MSC, 4, 1), syn(), syn()]);
    assert_eq!(out, []);
}

#[test]
fn a_dropped_pointer_frame_is_not_activity() {
    let mut t = Translator::new(D, Kind::Pointer);
    let out = run(
        &mut t,
        Instant::now(),
        &[ev(EV_KEY, BTN_LEFT, 1), ev(EV_SYN, SYN_DROPPED, 0), syn()],
    );
    assert_eq!(out, []);
}

#[test]
fn a_frame_longer_than_a_frame_holds_goes_out_in_pieces() {
    use crate::daemon::FRAME_CAPACITY;
    let mut t = Translator::new(
        D,
        Kind::Keyboard {
            forward_pointer: true,
        },
    );
    let events: Vec<RawEvent> = (0..FRAME_CAPACITY as i32 + 2)
        .map(|v| ev(EV_REL, 0, v))
        .collect();
    let mut input = events.clone();
    input.push(syn());
    let out = run(&mut t, Instant::now(), &input);
    let (head, tail) = events.split_at(FRAME_CAPACITY);
    assert_eq!(
        out,
        [
            DeviceMsg::Pointer {
                dev: D,
                frame: Frame::try_from(head).unwrap()
            },
            DeviceMsg::Pointer {
                dev: D,
                frame: Frame::try_from(tail).unwrap()
            },
        ]
    );
}
