//! Pointer activity and an undecided tap-and-hold key, through the daemon
//! with the real engine (keys.md, Pointer awareness; R-R2-A-1): a button
//! press or the wheel, from a watched pointer or forwarded from a combo
//! receiver, resolves CapsLock as its hold before the click goes out;
//! motion does not, so a tap made while the mouse moves is still a tap.

use super::*;
use crate::fixtures::*;

const CAPS: &str = "[[multipurpose]]\nname = \"caps\"\n[multipurpose.map]\nCAPSLOCK = { tap = \"ESC\", hold = \"Cmd\" }\n";

/// A real engine with CapsLock tapping Esc and holding as Cmd, roles
/// suspended for `suspend_ms`.
fn rig(suspend_ms: u32) -> RealRig {
    RealRig::start_with_modmaps(
        vec![
            ("event4", magic_keyboard()),
            ("event5", mouse()),
            ("event9", combo_receiver()),
        ],
        &format!("[timeouts]\nsuspend_ms = {suspend_ms}\n"),
        CAPS,
    )
}

fn code(name: &str) -> u16 {
    key(name).code()
}

fn ev(kind: u16, code: u16, value: i32) -> RawEvent {
    RawEvent { kind, code, value }
}

fn frame(events: &[RawEvent]) -> Frame {
    Frame::try_from(events).unwrap()
}

#[test]
fn a_caps_tap_under_continuous_motion_still_types_esc() {
    for suspend in [1000, 0] {
        let mut rig = rig(suspend);
        let (kb, mouse, combo) = (rig.id("event4"), rig.id("event5"), rig.id("event9"));
        rig.msg(DeviceMsg::Activity {
            dev: mouse,
            kind: Motion,
        });
        rig.msg(k(kb, "CAPSLOCK", 1));
        for i in 0..16 {
            rig.advance(Duration::from_millis(5));
            if i % 2 == 0 {
                rig.msg(DeviceMsg::Activity {
                    dev: mouse,
                    kind: Motion,
                });
            } else {
                rig.msg(DeviceMsg::Pointer {
                    dev: combo,
                    frame: frame(&[ev(2, 0, 3), ev(2, 1, -2)]),
                });
            }
        }
        rig.msg(k(kb, "CAPSLOCK", 0));
        let ops = rig.take();
        assert_eq!(
            keys(&ops),
            [(code("ESC"), 1), (code("ESC"), 0)],
            "suspend {suspend}: {ops:?}"
        );
    }
}

#[test]
fn a_click_on_a_watched_mouse_while_caps_is_held_is_a_ctrl_click() {
    let mut rig = rig(1000);
    let (kb, mouse) = (rig.id("event4"), rig.id("event5"));
    rig.msg(k(kb, "CAPSLOCK", 1));
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    assert_eq!(keys(&rig.take()), [], "undecided");
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Button,
    });
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 1)]);
    rig.msg(k(kb, "CAPSLOCK", 0));
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 0)], "no Esc");
}

#[test]
fn a_combo_click_while_caps_is_held_arrives_with_ctrl_down_first() {
    let mut rig = rig(1000);
    let (kb, combo) = (rig.id("event4"), rig.id("event9"));
    rig.msg(k(kb, "CAPSLOCK", 1));
    let motion = [ev(2, 0, 3)];
    rig.msg(DeviceMsg::Pointer {
        dev: combo,
        frame: frame(&motion),
    });
    assert_eq!(rig.take(), [Op::Pointer(motion.to_vec())], "undecided");
    // Motion and the press in one frame: the press decides it.
    let click = [ev(2, 0, 1), ev(1, 0x110, 1)];
    rig.msg(DeviceMsg::Pointer {
        dev: combo,
        frame: frame(&click),
    });
    assert_eq!(
        rig.take(),
        [Op::Key(code("LEFTCTRL"), 1), Op::Pointer(click.to_vec())]
    );
    rig.msg(k(kb, "CAPSLOCK", 0));
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 0)], "no Esc");
}

#[test]
fn the_wheel_decides_it_too() {
    // Ctrl-scroll (zoom) needs Ctrl down before the first wheel step.
    let mut rig = rig(1000);
    let (kb, combo) = (rig.id("event4"), rig.id("event9"));
    rig.msg(k(kb, "CAPSLOCK", 1));
    let wheel = [ev(2, 0x08, -1), ev(2, 0x0b, -120)];
    rig.msg(DeviceMsg::Pointer {
        dev: combo,
        frame: frame(&wheel),
    });
    assert_eq!(
        rig.take(),
        [Op::Key(code("LEFTCTRL"), 1), Op::Pointer(wheel.to_vec())]
    );
}
