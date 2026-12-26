//! Which kind of pointer activity a frame is (keys.md, Pointer awareness;
//! R-R2-A-1, R-R3-AB-1): a physical button press or the wheel decides an
//! undecided tap-and-hold key; motion, touch contact included, does not.

use super::tests::{BTN_LEFT, D, clicked, ev, moved, run, syn};
use super::*;

const BTN_TOUCH: u16 = 0x14a;
const BTN_TOOL_FINGER: u16 = 0x145;
const BTN_TOOL_DOUBLETAP: u16 = 0x14d;
const ABS_MT_POSITION_X: u16 = 0x35;

/// Touch contact and tool proximity, by name (input-event-codes.h).
const TOUCH: [(u16, &str); 13] = [
    (0x140, "BTN_TOOL_PEN"),
    (0x141, "BTN_TOOL_RUBBER"),
    (0x142, "BTN_TOOL_BRUSH"),
    (0x143, "BTN_TOOL_PENCIL"),
    (0x144, "BTN_TOOL_AIRBRUSH"),
    (0x145, "BTN_TOOL_FINGER"),
    (0x146, "BTN_TOOL_MOUSE"),
    (0x147, "BTN_TOOL_LENS"),
    (0x148, "BTN_TOOL_QUINTTAP"),
    (0x14a, "BTN_TOUCH"),
    (0x14d, "BTN_TOOL_DOUBLETAP"),
    (0x14e, "BTN_TOOL_TRIPLETAP"),
    (0x14f, "BTN_TOOL_QUADTAP"),
];

/// Physical buttons, by name: a sample of every block.
const PHYSICAL: [(u16, &str); 16] = [
    (0x100, "BTN_0"),
    (0x109, "BTN_9"),
    (0x110, "BTN_LEFT"),
    (0x111, "BTN_RIGHT"),
    (0x112, "BTN_MIDDLE"),
    (0x116, "BTN_BACK"),
    (0x117, "BTN_TASK"),
    (0x120, "BTN_TRIGGER"),
    (0x12f, "BTN_DEAD"),
    (0x130, "BTN_SOUTH"),
    (0x13e, "BTN_THUMBR"),
    (0x149, "BTN_STYLUS3"),
    (0x14b, "BTN_STYLUS"),
    (0x14c, "BTN_STYLUS2"),
    (0x150, "BTN_GEAR_DOWN"),
    (0x2c0, "BTN_TRIGGER_HAPPY1"),
];

#[test]
fn a_frame_with_a_button_press_or_a_wheel_step_is_button_class() {
    use PointerActivity::{Button, Motion};
    let cases: [(&[RawEvent], PointerActivity); 13] = [
        (&[], Motion),
        (&[ev(EV_REL, 0, 3), ev(EV_REL, 1, -2)], Motion),
        (&[ev(EV_ABS, ABS_MT_POSITION_X, 100)], Motion),
        (&[ev(EV_KEY, BTN_LEFT, 0)], Motion),
        (&[ev(EV_KEY, BTN_TOUCH, 0)], Motion),
        (&[ev(EV_REL, 0, 1), ev(EV_KEY, BTN_LEFT, 1)], Button),
        (&[ev(EV_KEY, BTN_TOUCH, 1)], Motion),
        (
            &[ev(EV_KEY, BTN_TOUCH, 1), ev(EV_KEY, BTN_TOOL_FINGER, 1)],
            Motion,
        ),
        // A clickpad press: the finger touches and the pad clicks.
        (&[ev(EV_KEY, BTN_TOUCH, 1), ev(EV_KEY, BTN_LEFT, 1)], Button),
        (&[ev(EV_REL, 0x08, -1)], Button),
        (&[ev(EV_REL, 0x06, 1), ev(EV_REL, 0x0c, 120)], Button),
        (&[ev(EV_REL, 0x0b, -120)], Button),
        (
            &[ev(EV_KEY, BTN_TOOL_DOUBLETAP, 1), ev(EV_ABS, 0x35, 9)],
            Motion,
        ),
    ];
    for (events, want) in cases {
        assert_eq!(activity_of(events), want, "{events:?}");
    }
    // A key that is not a button, pressed, is not a click.
    assert_eq!(activity_of(&[ev(EV_KEY, 30, 1)]), Motion);
}

#[test]
fn touch_contact_is_motion_and_physical_buttons_are_buttons() {
    use PointerActivity::{Button, Motion};
    for (code, name) in TOUCH {
        assert!(is_button(code) && is_touch_contact(code), "{name}");
        for value in [0, 1, 2] {
            assert_eq!(
                activity_of(&[ev(EV_KEY, code, value)]),
                Motion,
                "{name} {value}"
            );
        }
    }
    for (code, name) in PHYSICAL {
        assert!(is_button(code) && !is_touch_contact(code), "{name}");
        assert_eq!(activity_of(&[ev(EV_KEY, code, 1)]), Button, "{name}");
        assert_eq!(activity_of(&[ev(EV_KEY, code, 0)]), Motion, "{name} up");
    }
    // Every button code is exactly one of the two.
    let touch: Vec<u16> = TOUCH.iter().map(|&(c, _)| c).collect();
    for code in (0x100..0x160).chain(0x2c0..0x2e8) {
        let want = if touch.contains(&code) {
            Motion
        } else {
            Button
        };
        assert_eq!(is_touch_contact(code), touch.contains(&code), "{code:#x}");
        assert_eq!(activity_of(&[ev(EV_KEY, code, 1)]), want, "{code:#x}");
    }
}

#[test]
fn touch_contact_on_a_watched_pointer_is_rate_limited_like_motion() {
    // A finger landing is not a click: it is reported as motion, at most
    // once per interval, while a physical click right after still is.
    let mut t = Translator::new(D, Kind::Pointer);
    let t0 = Instant::now();
    let land = [
        ev(EV_KEY, BTN_TOUCH, 1),
        ev(EV_KEY, BTN_TOOL_FINGER, 1),
        syn(),
    ];
    assert_eq!(run(&mut t, t0, &land), [moved()]);
    let lift = [
        ev(EV_KEY, BTN_TOUCH, 0),
        ev(EV_KEY, BTN_TOOL_FINGER, 0),
        syn(),
    ];
    assert_eq!(run(&mut t, t0, &lift), []);
    assert_eq!(run(&mut t, t0, &land), []);
    let press = [ev(EV_KEY, BTN_LEFT, 1), syn()];
    assert_eq!(run(&mut t, t0, &press), [clicked()]);
    let later = t0 + ACTIVITY_INTERVAL;
    assert_eq!(run(&mut t, later, &land), [moved()]);
}

#[test]
fn the_wheel_is_never_rate_limited_away() {
    // Ctrl-scroll needs Ctrl down before the wheel step goes out, so every
    // wheel frame is reported, as every click is.
    let mut t = Translator::new(D, Kind::Pointer);
    let t0 = Instant::now();
    assert_eq!(run(&mut t, t0, &[ev(EV_REL, 0, 1), syn()]), [moved()]);
    let wheel = [ev(EV_REL, 0x08, -1), syn()];
    assert_eq!(run(&mut t, t0, &wheel), [clicked()]);
    assert_eq!(run(&mut t, t0, &wheel), [clicked()]);
    // Motion right after is still rate-limited.
    assert_eq!(run(&mut t, t0, &[ev(EV_REL, 0, 1), syn()]), []);
}

#[test]
fn a_click_before_motion_in_the_same_frame_is_still_a_click() {
    // A USB mouse reports its button byte before X and Y, and a clickpad
    // its click before the position, so the events after a press must not
    // clear it (R-R4-3).
    const ABS_X: u16 = 0x00;
    let frames: [&[RawEvent]; 2] = [
        &[
            ev(EV_KEY, BTN_LEFT, 1),
            ev(EV_REL, 0, 3),
            ev(EV_REL, 1, -2),
            syn(),
        ],
        &[
            ev(EV_KEY, BTN_TOUCH, 1),
            ev(EV_KEY, BTN_LEFT, 1),
            ev(EV_ABS, ABS_X, 400),
            ev(EV_ABS, ABS_MT_POSITION_X, 400),
            syn(),
        ],
    ];
    let t0 = Instant::now();
    for frame in frames {
        let mut t = Translator::new(D, Kind::Pointer);
        assert_eq!(run(&mut t, t0, frame), [clicked()], "{frame:?}");
        // Right after a motion report, too, when motion would be dropped.
        let mut t = Translator::new(D, Kind::Pointer);
        assert_eq!(run(&mut t, t0, &[ev(EV_REL, 0, 1), syn()]), [moved()]);
        assert_eq!(run(&mut t, t0, frame), [clicked()], "{frame:?}");
    }
}

#[test]
fn motion_after_a_click_reports_motion_again() {
    let mut t = Translator::new(D, Kind::Pointer);
    let t0 = Instant::now();
    assert_eq!(
        run(&mut t, t0, &[ev(EV_KEY, BTN_LEFT, 1), syn()]),
        [clicked()]
    );
    let later = t0 + ACTIVITY_INTERVAL;
    assert_eq!(run(&mut t, later, &[ev(EV_REL, 0, 1), syn()]), [moved()]);
}

#[test]
fn typing_on_a_watched_device_is_not_pointer_activity() {
    // A keyboard with a touchpad on its own node is watched as a pointer
    // (R-R2-B-2): its keys are not activity, its touch and buttons are.
    const KEY_A: u16 = 30;
    let t0 = Instant::now();
    for typing in [
        [ev(EV_KEY, KEY_A, 1), syn()],
        [ev(EV_KEY, KEY_A, 2), syn()],
        [ev(EV_KEY, KEY_A, 0), syn()],
    ] {
        let mut t = Translator::new(D, Kind::Pointer);
        assert_eq!(run(&mut t, t0, &typing), [], "{typing:?}");
    }
    let mut t = Translator::new(D, Kind::Pointer);
    let touch = [ev(EV_KEY, KEY_A, 1), ev(EV_KEY, BTN_TOUCH, 1), syn()];
    assert_eq!(run(&mut t, t0, &touch), [moved()]);
    let slide = t0 + ACTIVITY_INTERVAL;
    let moving = [
        ev(EV_ABS, ABS_MT_POSITION_X, 120),
        ev(EV_KEY, KEY_A, 0),
        syn(),
    ];
    assert_eq!(run(&mut t, slide, &moving), [moved()]);
}
