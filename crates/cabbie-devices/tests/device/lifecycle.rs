//! Hotplug, EBUSY, unplugging mid-chord, SetEnabled and shutdown.

use std::sync::mpsc;

use cabbie_devices::Mode;
use cabbie_devices::daemon::{Control, DeviceState};
use cabbie_devices::linux::device_test;
use cabbie_devices::linux::open::open;
use cabbie_devices::linux::sysfs::Roots;

use crate::support::*;

const KEY_A: u16 = 30;
const KEY_B: u16 = 48;
const KEY_F16: u16 = 186;

#[test]
fn starts_with_no_keyboards_and_grabs_one_plugged_in_later() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("hotplug");
    {
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        let (ours, _) = cabbie.records();
        assert!(
            ours.iter().all(|r| r.state != DeviceState::Grabbed),
            "{ours:?}"
        );
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Grabbed)
        ));
        assert!(grabbed(&p, &kbd));
        kbd.key(KEY_A, 1);
        kbd.key(KEY_A, 0);
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        // Unplugged: the record goes away.
        let event = kbd.event.clone();
        drop(kbd);
        assert!(eventually(|| cabbie
            .records()
            .0
            .iter()
            .all(|r| r.event != event)));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn a_busy_keyboard_is_left_alone_until_replugged() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("ebusy");
    {
        let kbd = SourceDevice::keyboard(&p, "kbd");
        // Another program (this test) holds the grab.
        let holder = open(&Roots::default(), &kbd.event, &Mode::Test(p.clone()), true)
            .expect("the test grabs its own keyboard");
        let cabbie = Cabbie::start(&p, None);
        assert_eq!(cabbie.state(&kbd), Some(DeviceState::Busy));
        // Letting go does not make cabbie retry: only a replug does.
        drop(holder);
        cabbie.control(Control::SetEnabled(false));
        cabbie.control(Control::SetEnabled(true));
        assert_eq!(cabbie.state(&kbd), Some(DeviceState::Busy));
        assert!(!grabbed(&p, &kbd));
        drop(kbd);
        let replugged = SourceDevice::keyboard(&p, "kbd");
        assert!(eventually(
            || cabbie.state(&replugged) == Some(DeviceState::Grabbed)
        ));
        assert!(grabbed(&p, &replugged));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn unplugging_mid_chord_releases_held_keys() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("unplug");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_A, 1);
        out.expect(&[(EV_KEY, KEY_A, 1)]);
        drop(kbd);
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn set_enabled_false_releases_grabs_and_keys_and_true_grabs_again() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("enable");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_A, 1);
        out.expect(&[(EV_KEY, KEY_A, 1)]);
        cabbie.control(Control::SetEnabled(false));
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
        assert_eq!(cabbie.state(&kbd), Some(DeviceState::Disabled));
        assert!(!grabbed(&p, &kbd));
        // A is still down, so the grab waits for its release, which goes
        // to the desktop (R-X-B-1).
        cabbie.control(Control::SetEnabled(true));
        assert!(matches!(
            cabbie.state(&kbd),
            Some(DeviceState::AwaitingRelease { .. })
        ));
        assert!(!grabbed(&p, &kbd));
        out.clear();
        kbd.key(KEY_A, 0);
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Grabbed)
        ));
        assert!(grabbed(&p, &kbd));
        kbd.key(KEY_B, 1);
        kbd.key(KEY_B, 0);
        // Nothing of A on cabbie's keyboard; B is typed.
        out.expect(&[(EV_KEY, KEY_B, 1), (EV_KEY, KEY_B, 0)]);
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn shutdown_releases_every_held_key() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("shutdown");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let (reader_tx, reader_rx) = mpsc::channel::<OutputReader>();
        let (seen_tx, seen_rx) = mpsc::channel();
        // Runs on cabbie's thread after the release, before its outputs are
        // destroyed: wait there until the releases have been read.
        let on_stopped = Box::new(move || {
            let out = reader_rx.recv().unwrap();
            let got = out
                .wait_for(|v| v.contains(&(EV_KEY, KEY_A, 0)) && v.contains(&(EV_KEY, KEY_B, 0)));
            seen_tx.send(got).unwrap();
        });
        let cabbie = Cabbie::start(&p, Some(on_stopped));
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_A, 1);
        kbd.key(KEY_B, 1);
        out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_B, 1)]);
        reader_tx.send(out).unwrap();
        assert_eq!(cabbie.stop().unwrap(), "test");
        let got = seen_rx.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(&got[..2], [(EV_KEY, KEY_A, 1), (EV_KEY, KEY_B, 1)]);
        let mut releases = got[2..].to_vec();
        releases.sort();
        assert_eq!(releases, [(EV_KEY, KEY_A, 0), (EV_KEY, KEY_B, 0)]);
        assert!(!grabbed(&p, &kbd));
    }
    assert_no_leftovers(&p);
}

#[test]
fn disabling_releases_a_button_held_on_a_combo_receiver() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("btnrel");
    {
        let mut combo = SourceDevice::combo(&p);
        let cabbie = Cabbie::start(&p, None);
        let pointer = OutputReader::open(&p, "pointer");
        combo.emit(&[(EV_KEY, BTN_LEFT, 1)]);
        pointer.expect(&[(EV_KEY, BTN_LEFT, 1)]);
        cabbie.control(Control::SetEnabled(false));
        pointer.expect(&[(EV_KEY, BTN_LEFT, 1), (EV_KEY, BTN_LEFT, 0)]);
        assert_eq!(cabbie.state(&combo), Some(DeviceState::Disabled));
        // The emergency release (F16) does the same. The left button is
        // still down, so the grab waits for its release (R-X-B-1).
        cabbie.control(Control::SetEnabled(true));
        assert!(matches!(
            cabbie.state(&combo),
            Some(DeviceState::AwaitingRelease { .. })
        ));
        pointer.clear();
        combo.emit(&[(EV_KEY, BTN_LEFT, 0)]);
        assert!(eventually(
            || cabbie.state(&combo) == Some(DeviceState::Grabbed)
        ));
        combo.emit(&[(EV_KEY, BTN_LEFT + 1, 1)]);
        pointer.wait_for(|v| v.contains(&(EV_KEY, BTN_LEFT + 1, 1)));
        combo.key(KEY_F16, 1);
        let got = pointer.wait_for(|v| v.contains(&(EV_KEY, BTN_LEFT + 1, 0)));
        assert!(got.ends_with(&[(EV_KEY, BTN_LEFT + 1, 0)]), "{got:?}");
        assert!(eventually(
            || cabbie.state(&combo) == Some(DeviceState::Disabled)
        ));
        drop(cabbie);
    }
    assert_no_leftovers(&p);
}

#[test]
fn a_panic_on_the_daemon_thread_lets_go_of_every_device() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("panic");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let cabbie = Cabbie::start(&p, None);
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_A, 1);
        out.expect(&[(EV_KEY, KEY_A, 1)]);
        assert!(grabbed(&p, &kbd));
        cabbie.control(Control::Run(Box::new(|_, _| {
            panic!("device test: a panic on the daemon thread, on purpose")
        })));
        assert!(cabbie.join().is_err(), "the serve thread panicked");
        // Unwinding released the grab, and destroyed the outputs, which the
        // leftover check below confirms. (Their releases are written just
        // before the outputs go, too late for a reader to be sure to see
        // them; the unit test in `serve` checks that order.)
        assert!(!grabbed(&p, &kbd));
        kbd.key(KEY_A, 0);
    }
    assert_no_leftovers(&p);
}
