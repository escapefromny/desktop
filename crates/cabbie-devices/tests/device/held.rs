//! A keyboard with a key or button down is not grabbed until everything on
//! it is released (R-X-B-1). A reader on the source without a grab stands
//! in for the desktop: it must see the release, or the desktop would keep
//! the key down and repeat it.

use cabbie_devices::daemon::{Control, DeviceState};
use cabbie_devices::linux::device_test;

use crate::support::*;

const KEY_A: u16 = 30;
const KEY_R: u16 = 19;
const KEY_LEFTCTRL: u16 = 29;
const KEY_LEFTMETA: u16 = 125;

fn awaiting(state: Option<DeviceState>) -> bool {
    matches!(state, Some(DeviceState::AwaitingRelease { .. }))
}

#[test]
fn a_key_held_at_start_is_released_on_the_desktop_before_the_grab() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("held");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let desktop = OutputReader::desktop(&p, &kbd);
        kbd.key(KEY_A, 1);
        desktop.expect(&[(EV_KEY, KEY_A, 1)]);
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        assert!(awaiting(cabbie.state(&kbd)), "{:?}", cabbie.state(&kbd));
        assert!(!grabbed(&p, &kbd), "grabbed with A down");
        kbd.key(KEY_A, 0);
        desktop.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        assert!(
            eventually(|| cabbie.state(&kbd) == Some(DeviceState::Grabbed)),
            "{:?}",
            cabbie.state(&kbd)
        );
        assert!(grabbed(&p, &kbd));
        // The next keys are cabbie's alone, remapped; nothing from before
        // the grab (A's release) went out on cabbie's keyboard.
        desktop.clear();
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
        assert_eq!(desktop.seen(), []);
        assert_eq!(cabbie.stop().unwrap(), "test");
        assert!(!grabbed(&p, &kbd));
    }
    assert_no_leftovers(&p);
}

#[test]
fn a_button_held_on_a_combo_receiver_is_released_on_the_desktop_first() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("heldbtn");
    {
        let mut combo = SourceDevice::combo(&p);
        let desktop = OutputReader::desktop(&p, &combo);
        combo.key(BTN_LEFT, 1);
        desktop.expect(&[(EV_KEY, BTN_LEFT, 1)]);
        let cabbie = Cabbie::start(&p, None);
        let pointer = OutputReader::open(&p, "pointer");
        assert!(awaiting(cabbie.state(&combo)), "{:?}", cabbie.state(&combo));
        // The drag goes on on the desktop, not through cabbie.
        combo.emit(&[(EV_REL, 0, 3)]);
        combo.key(BTN_LEFT, 0);
        desktop.expect(&[(EV_KEY, BTN_LEFT, 1), (EV_REL, 0, 3), (EV_KEY, BTN_LEFT, 0)]);
        assert!(eventually(
            || cabbie.state(&combo) == Some(DeviceState::Grabbed)
        ));
        // Grabbed, its pointer events are forwarded; nothing from before
        // the grab was.
        desktop.clear();
        combo.emit(&[(EV_REL, 0, 5)]);
        pointer.expect(&[(EV_REL, 0, 5)]);
        assert_eq!(desktop.seen(), []);
        drop(cabbie);
        assert!(!grabbed(&p, &combo));
    }
    assert_no_leftovers(&p);
}

#[test]
fn enabling_with_a_key_down_waits_and_stopping_meanwhile_lets_go() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("heldon");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        assert_eq!(cabbie.state(&kbd), Some(DeviceState::Grabbed));
        cabbie.control(Control::SetEnabled(false));
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Disabled)
        ));
        let desktop = OutputReader::desktop(&p, &kbd);
        kbd.key(KEY_A, 1);
        desktop.expect(&[(EV_KEY, KEY_A, 1)]);
        cabbie.control(Control::SetEnabled(true));
        assert!(eventually(|| awaiting(cabbie.state(&kbd))));
        assert!(!grabbed(&p, &kbd));
        // Stopped while it waits: nothing to let go of, and the reader
        // stops; the release still reaches the desktop.
        assert_eq!(cabbie.stop().unwrap(), "test");
        kbd.key(KEY_A, 0);
        desktop.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        assert!(!grabbed(&p, &kbd));
    }
    assert_no_leftovers(&p);
}
