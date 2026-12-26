//! Pointer activity and the release paths with the real engine (keys.md,
//! Pointer awareness and Lifecycle).

use super::*;
use crate::fixtures::*;

/// A real engine whose roles stay suspended for 10 s unless the pointer
/// is active.
fn rig() -> RealRig {
    RealRig::start(
        vec![
            ("event4", magic_keyboard()),
            ("event5", mouse()),
            ("event9", combo_receiver()),
        ],
        "[timeouts]\nsuspend_ms = 10000\n",
    )
}

fn code(name: &str) -> u16 {
    key(name).code()
}

#[test]
fn a_watched_pointer_resumes_a_suspended_cmd_as_ctrl() {
    let mut rig = rig();
    let (kb, mouse) = (rig.id("event4"), rig.id("event5"));
    rig.msg(k(kb, "LEFTMETA", 1));
    assert_eq!(keys(&rig.take()), [], "suspended");
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 1)]);
    rig.msg(k(kb, "LEFTMETA", 0));
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 0)]);
}

#[test]
fn forwarded_combo_pointer_events_resume_it_too() {
    let mut rig = rig();
    let (kb, combo) = (rig.id("event4"), rig.id("event9"));
    rig.msg(k(kb, "LEFTMETA", 1));
    rig.take();
    let frame = vec![RawEvent {
        kind: 2,
        code: 0,
        value: 3,
    }];
    rig.msg(DeviceMsg::Pointer {
        dev: combo,
        frame: Frame::try_from(&frame[..]).unwrap(),
    });
    assert_eq!(
        rig.take(),
        [Op::Key(code("LEFTCTRL"), 1), Op::Pointer(frame)]
    );
}

/// Cmd-click has to arrive as Ctrl-click: on a forwarded pointer, cabbie
/// writes the resumed modifier before the click it forwards.
#[test]
fn a_combo_click_lands_after_the_resumed_modifier() {
    let mut rig = rig();
    let (kb, combo) = (rig.id("event4"), rig.id("event9"));
    rig.msg(k(kb, "LEFTMETA", 1));
    assert_eq!(keys(&rig.take()), [], "suspended");
    let click = vec![RawEvent {
        kind: 1,
        code: 0x110,
        value: 1,
    }];
    rig.msg(DeviceMsg::Pointer {
        dev: combo,
        frame: Frame::try_from(&click[..]).unwrap(),
    });
    assert_eq!(
        rig.take(),
        [Op::Key(code("LEFTCTRL"), 1), Op::Pointer(click)]
    );
    // Once resumed, a later frame goes out alone.
    let release = vec![RawEvent {
        kind: 1,
        code: 0x110,
        value: 0,
    }];
    rig.msg(DeviceMsg::Pointer {
        dev: combo,
        frame: Frame::try_from(&release[..]).unwrap(),
    });
    assert_eq!(rig.take(), [Op::Pointer(release)]);
}

#[test]
fn pointer_activity_while_disabled_does_not_reach_the_engine() {
    let mut rig = rig();
    let (kb, mouse) = (rig.id("event4"), rig.id("event5"));
    rig.control(Control::SetEnabled(false));
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    rig.control(Control::SetEnabled(true));
    rig.take();
    // Had the activity been recorded, Cmd would go out at once (recency).
    rig.msg(k(kb, "LEFTMETA", 1));
    assert_eq!(keys(&rig.take()), [], "suspended");
}

#[test]
fn disabling_mid_hold_releases_and_the_stale_release_is_ignored() {
    let mut rig = rig();
    let (kb, mouse) = (rig.id("event4"), rig.id("event5"));
    rig.msg(k(kb, "LEFTMETA", 1));
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    rig.msg(k(kb, "A", 1));
    let ops = rig.take();
    assert_eq!(left_down(&ops), [code("LEFTCTRL"), code("A")], "{ops:?}");
    rig.control(Control::SetEnabled(false));
    let mut ops2 = ops.clone();
    ops2.extend(rig.take());
    assert_eq!(left_down(&ops2), [] as [u16; 0], "{ops2:?}");
    assert!(rig.daemon.engine().engine().output_down().next().is_none());
    // Enabled again, the keys still physically down do nothing.
    rig.control(Control::SetEnabled(true));
    rig.take();
    rig.msg(k(kb, "A", 0));
    rig.msg(k(kb, "LEFTMETA", 0));
    assert_eq!(keys(&rig.take()), []);
}

#[test]
fn shutdown_mid_hold_releases_every_key_before_closing() {
    let mut rig = rig();
    let (kb, mouse) = (rig.id("event4"), rig.id("event5"));
    rig.msg(k(kb, "LEFTMETA", 1));
    rig.msg(DeviceMsg::Activity {
        dev: mouse,
        kind: Motion,
    });
    rig.msg(k(kb, "A", 1));
    let mut ops = rig.take();
    assert_eq!(
        rig.daemon
            .handle(Event::Control(Control::Shutdown("t".into()))),
        Some("t".into())
    );
    rig.daemon.shutdown();
    let tail = rig.take();
    let close = tail.iter().position(|o| *o == Op::Close(kb)).unwrap();
    ops.extend_from_slice(&tail[..close]);
    assert_eq!(left_down(&ops), [] as [u16; 0], "{ops:?}");
}

#[test]
fn a_touch_keyboard_is_watched_and_its_touch_resumes_cmd() {
    // keys.md, Pointer awareness: touch contact on any pointer resumes a
    // suspended modifier, including the touchpad of a keyboard that cabbie
    // leaves ungrabbed (R-R2-B-2).
    let mut rig = RealRig::start(
        vec![("event4", magic_keyboard()), ("event7", touch_keyboard())],
        "[timeouts]\nsuspend_ms = 10000\n",
    );
    assert_eq!(rig.state("event7"), DeviceState::Watched);
    let (kb, touch) = (rig.id("event4"), rig.id("event7"));
    rig.msg(k(kb, "LEFTMETA", 1));
    assert_eq!(keys(&rig.take()), [], "suspended");
    // Touch contact is motion (R-R3-AB-1), and motion resumes.
    rig.msg(DeviceMsg::Activity {
        dev: touch,
        kind: Motion,
    });
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 1)]);
    // Its keys are not cabbie's: a key message from it is dropped.
    rig.msg(k(touch, "A", 1));
    assert_eq!(keys(&rig.take()), []);
    rig.msg(k(kb, "LEFTMETA", 0));
    assert_eq!(keys(&rig.take()), [(code("LEFTCTRL"), 0)]);
}
