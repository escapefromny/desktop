//! The engine's fixed keys through the real serve path: F16, and Left
//! Ctrl, Left Alt and Escape held together for 2 s, disable cabbie; F15
//! changes nothing on the output (keys.md, Lifecycle).

use std::time::{Duration, Instant};

use cabbie_core::EMERGENCY_HOLD;
use cabbie_devices::daemon::{Control, DeviceState};
use cabbie_devices::linux::device_test;

use crate::support::*;

const KEY_ESC: u16 = 1;
const KEY_A: u16 = 30;
const KEY_LEFTCTRL: u16 = 29;
const KEY_LEFTALT: u16 = 56;
const KEY_F15: u16 = 185;
const KEY_F16: u16 = 186;

/// The keys `events` leave down.
fn left_down(events: &[(u16, u16, i32)]) -> Vec<u16> {
    let mut down = Vec::new();
    for &(t, code, value) in events {
        match (t, value) {
            (EV_KEY, 1) => down.push(code),
            (EV_KEY, 0) => down.retain(|&c| c != code),
            _ => {}
        }
    }
    down
}

#[test]
fn f16_releases_held_keys_and_lets_go_of_every_keyboard() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("f16");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let kbd2 = SourceDevice::keyboard(&p, "kbd2");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_A, 1);
        out.expect(&[(EV_KEY, KEY_A, 1)]);
        kbd.key(KEY_F16, 1);
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Disabled)
        ));
        assert_eq!(cabbie.state(&kbd2), Some(DeviceState::Disabled));
        assert!(!grabbed(&p, &kbd));
        assert!(!grabbed(&p, &kbd2));
        // Only SetEnabled(true) grabs again: kbd2 at once, kbd once A and
        // F16, still down, are released (R-X-B-1).
        cabbie.control(Control::SetEnabled(true));
        assert_eq!(cabbie.state(&kbd2), Some(DeviceState::Grabbed));
        assert!(matches!(
            cabbie.state(&kbd),
            Some(DeviceState::AwaitingRelease { .. })
        ));
        assert!(!grabbed(&p, &kbd));
        kbd.key(KEY_F16, 0);
        kbd.key(KEY_A, 0);
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Grabbed)
        ));
        assert!(grabbed(&p, &kbd));
        assert!(grabbed(&p, &kbd2));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn holding_ctrl_alt_escape_disables_after_two_seconds() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("chord");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        for code in [KEY_LEFTCTRL, KEY_LEFTALT, KEY_ESC] {
            kbd.key(code, 1);
        }
        let held = Instant::now();
        // Not yet, inside the hold time (checked only while still inside
        // it, so a slow host cannot fail this).
        std::thread::sleep(Duration::from_millis(500));
        let state = cabbie.state(&kbd);
        if held.elapsed() < EMERGENCY_HOLD {
            assert_eq!(state, Some(DeviceState::Grabbed));
        }
        // The releases come out without any key being let go of.
        let got = out.wait_for(|v| v.contains(&(EV_KEY, KEY_ESC, 0)) && left_down(v).is_empty());
        assert!(held.elapsed() >= EMERGENCY_HOLD, "{got:?}");
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Disabled)
        ));
        assert!(!grabbed(&p, &kbd));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn f15_writes_nothing_and_keeps_the_grab() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("f15");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_F15, 1);
        kbd.key(KEY_F15, 0);
        kbd.key(KEY_A, 1);
        kbd.key(KEY_A, 0);
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        assert_eq!(cabbie.state(&kbd), Some(DeviceState::Grabbed));
        assert!(grabbed(&p, &kbd));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}
