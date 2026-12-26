//! Grabbing, remapping, forwarding and watching.

use cabbie_devices::daemon::DeviceState;
use cabbie_devices::linux::device_test;
use cabbie_devices::{Class, Reason};

use crate::support::*;

const KEY_A: u16 = 30;
const KEY_R: u16 = 19;
const KEY_C: u16 = 46;
const KEY_LEFTCTRL: u16 = 29;
const KEY_LEFTMETA: u16 = 125;
const KEY_F13: u16 = 183;

#[test]
fn grabs_a_keyboard_and_remaps_through_the_engine() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("grab");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        assert_eq!(cabbie.state(&kbd), Some(DeviceState::Grabbed));
        assert!(grabbed(&p, &kbd));
        // A plain key passes through.
        kbd.key(KEY_A, 1);
        kbd.key(KEY_A, 0);
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        out.clear();
        // Cmd-R on a PC keyboard (apple by label) arrives as Ctrl-R.
        kbd.key(KEY_LEFTMETA, 1);
        kbd.key(KEY_R, 1);
        kbd.key(KEY_R, 0);
        kbd.key(KEY_LEFTMETA, 0);
        out.expect(&[
            (EV_KEY, KEY_LEFTCTRL, 1),
            (EV_KEY, KEY_R, 1),
            (EV_KEY, KEY_R, 0),
            (EV_KEY, KEY_LEFTCTRL, 0),
        ]);
        assert_eq!(cabbie.stop().unwrap(), "test");
        // cabbie let go of the keyboard.
        assert!(!grabbed(&p, &kbd));
    }
    assert_no_leftovers(&p);
}

#[test]
fn two_keyboards_merge_into_one_output() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("two");
    {
        let mut a = SourceDevice::keyboard(&p, "kbd");
        let mut b = SourceDevice::keyboard(&p, "kbd2");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        // Cmd held on one keyboard plus C on the other is Cmd-C. Each
        // keyboard has its own reader thread, so the test waits for Cmd to
        // be in effect (Cmd-F13 out) before typing on the other one.
        a.key(KEY_LEFTMETA, 1);
        a.key(KEY_F13, 1);
        a.key(KEY_F13, 0);
        out.expect(&[
            (EV_KEY, KEY_LEFTCTRL, 1),
            (EV_KEY, KEY_F13, 1),
            (EV_KEY, KEY_F13, 0),
        ]);
        b.key(KEY_C, 1);
        b.key(KEY_C, 0);
        out.wait_for(|v| v.contains(&(EV_KEY, KEY_C, 0)));
        a.key(KEY_LEFTMETA, 0);
        out.expect(&[
            (EV_KEY, KEY_LEFTCTRL, 1),
            (EV_KEY, KEY_F13, 1),
            (EV_KEY, KEY_F13, 0),
            (EV_KEY, KEY_C, 1),
            (EV_KEY, KEY_C, 0),
            (EV_KEY, KEY_LEFTCTRL, 0),
        ]);
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn forwards_combo_receiver_pointer_events_unchanged() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("combo");
    {
        let mut combo = SourceDevice::combo(&p);
        let cabbie = Cabbie::start(&p, None);
        let keys = OutputReader::open(&p, "keyboard");
        let pointer = OutputReader::open(&p, "pointer");
        assert_eq!(cabbie.state(&combo), Some(DeviceState::Grabbed));
        combo.emit(&[(EV_REL, 0, 5), (EV_REL, 1, -3)]);
        combo.emit(&[(EV_KEY, BTN_LEFT, 1)]);
        combo.emit(&[(EV_KEY, BTN_LEFT, 0)]);
        combo.emit(&[(EV_REL, 8, -1)]);
        combo.key(KEY_A, 1);
        combo.key(KEY_A, 0);
        pointer.expect(&[
            (EV_REL, 0, 5),
            (EV_REL, 1, -3),
            (EV_KEY, BTN_LEFT, 1),
            (EV_KEY, BTN_LEFT, 0),
            (EV_REL, 8, -1),
        ]);
        // Keys go to the keyboard, never the pointer, and vice versa.
        keys.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        assert_eq!(pointer.seen().len(), 5);
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

/// Cmd held (and suspended) on a combo receiver, then a click on it: the
/// resumed Ctrl reaches cabbie's keyboard before the click reaches its
/// pointer, so the desktop sees Ctrl-click (keys.md, Pointer awareness).
#[test]
fn a_combo_click_lands_after_the_resumed_modifier() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("cmdclick");
    {
        let mut combo = SourceDevice::combo(&p);
        let cabbie = Cabbie::start_with(&p, "[timeouts]\nsuspend_ms = 10000\n", None);
        let keys = OutputReader::open(&p, "keyboard");
        let pointer = OutputReader::open(&p, "pointer");
        combo.key(KEY_LEFTMETA, 1);
        combo.emit(&[(EV_KEY, BTN_LEFT, 1)]);
        keys.expect(&[(EV_KEY, KEY_LEFTCTRL, 1)]);
        pointer.expect(&[(EV_KEY, BTN_LEFT, 1)]);
        let ctrl = keys.time_of((EV_KEY, KEY_LEFTCTRL, 1)).unwrap();
        let click = pointer.time_of((EV_KEY, BTN_LEFT, 1)).unwrap();
        assert!(ctrl <= click, "Ctrl at {ctrl:?}, the click at {click:?}");
        combo.emit(&[(EV_KEY, BTN_LEFT, 0)]);
        combo.key(KEY_LEFTMETA, 0);
        keys.expect(&[(EV_KEY, KEY_LEFTCTRL, 1), (EV_KEY, KEY_LEFTCTRL, 0)]);
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn watches_a_pointer_without_grabbing_it() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("mouse");
    {
        let mut mouse = SourceDevice::mouse(&p);
        let cabbie = Cabbie::start(&p, None);
        assert_eq!(cabbie.state(&mouse), Some(DeviceState::Watched));
        assert!(!grabbed(&p, &mouse));
        // Its events are not forwarded: the desktop reads the mouse itself.
        let pointer = OutputReader::open(&p, "pointer");
        mouse.emit(&[(EV_REL, 0, 5)]);
        mouse.emit(&[(EV_KEY, BTN_LEFT, 1)]);
        mouse.emit(&[(EV_KEY, BTN_LEFT, 0)]);
        // Still watched after activity; nothing came out on the pointer.
        assert_eq!(cabbie.state(&mouse), Some(DeviceState::Watched));
        assert_eq!(pointer.seen(), []);
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn test_mode_opens_nothing_outside_the_prefix() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("iso");
    let other = prefix("iso-other");
    {
        let kbd = SourceDevice::keyboard(&p, "kbd");
        // Another test's keyboard, which the include rule would name if the
        // prefix were not checked: `<other> kbd` is not under `p`.
        let foreign = SourceDevice::keyboard(&other, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let (ours, rest) = cabbie.records();
        assert!(
            ours.iter()
                .any(|r| r.event == kbd.event && r.state == DeviceState::Grabbed)
        );
        for r in &ours {
            if r.facts.name.contains(" output ") {
                assert_eq!(r.classified.reason, Reason::OwnOutput, "{}", r.facts.name);
                assert_eq!(r.state, DeviceState::Left);
            }
        }
        assert!(!rest.is_empty(), "the host has other input devices");
        for r in &rest {
            assert_eq!(r.state, DeviceState::Left, "{}", r.facts.name);
            assert_eq!(
                r.classified.reason,
                Reason::NotUnderTestPrefix,
                "{}",
                r.facts.name
            );
            assert_eq!(r.classified.class, Class::Ignored, "{}", r.facts.name);
        }
        assert!(!grabbed(&other, &foreign));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
    assert_no_leftovers(&other);
}
