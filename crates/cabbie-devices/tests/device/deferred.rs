//! The deferred grab of a keyboard held at open, with events queued on
//! cabbie's fd when it comes (R-FXB3-1).
//!
//! evdev reads at most 32 events at a time from a fresh device, and the
//! kernel stops a read when that room is full, even mid-frame. The queue
//! here is made so that the 32nd event is X's press, before its frame's
//! `SYN_REPORT`: a reader that grabbed after that one read would leave X's
//! press in evdev's buffer, where the grab's flush cannot reach it, while
//! the flush drops X's release from the kernel's queue. cabbie would then
//! act on a press of X with no release: a stuck key.

use cabbie_devices::Mode;
use cabbie_devices::daemon::Opened;
use cabbie_devices::linux::backend::open_device;
use cabbie_devices::linux::device_test;
use cabbie_devices::linux::reader::Start;
use cabbie_devices::linux::sysfs::Roots;
use cabbie_devices::linux::translate::Kind;

use crate::reported::Reported;
use crate::support::*;

const KEY_A: u16 = 30;
const KEY_B: u16 = 48;
const KEY_X: u16 = 45;
const KEY_LEFTSHIFT: u16 = 42;

/// Opens a scanning keyboard with Shift down, as the backend does, so it
/// is held; queues Shift's release, `taps` taps of B (two events a frame,
/// no scan codes) and a scanned tap of X (three events a frame); lets the
/// reader grab it; and types A. Returns what the reader reported.
fn queue_then_type(tag: &str, taps: usize) -> Vec<(u16, i32)> {
    let p = prefix(tag);
    let got = {
        let mut kbd = SourceDevice::scanning_keyboard(&p, "kbd");
        let desktop = OutputReader::desktop(&p, &kbd);
        kbd.key(KEY_LEFTSHIFT, 1);
        desktop.expect(&[(EV_KEY, KEY_LEFTSHIFT, 1)]);
        let mode = Mode::Test(p.clone());
        let kind = Kind::Keyboard {
            forward_pointer: false,
        };
        let mut serial = 6;
        let (device, start, opened) =
            open_device(&Roots::default(), &kbd.event, &mode, kind, &mut serial).unwrap();
        assert_eq!(start, Start::Held { serial: 7 });
        assert_eq!(opened, Opened::Held { serial: 7 });
        assert!(!grabbed(&p, &kbd));

        let mut typed = vec![(KEY_LEFTSHIFT, 1), (KEY_LEFTSHIFT, 0)];
        kbd.key(KEY_LEFTSHIFT, 0);
        for _ in 0..taps {
            kbd.key(KEY_B, 1);
            kbd.key(KEY_B, 0);
            typed.extend([(KEY_B, 1), (KEY_B, 0)]);
        }
        kbd.scanned(KEY_X, 1);
        kbd.scanned(KEY_X, 0);
        typed.extend([(KEY_X, 1), (KEY_X, 0)]);
        // Once the desktop has them, they are queued on cabbie's fd too.
        let want: Vec<_> = typed.iter().map(|&(c, v)| (EV_KEY, c, v)).collect();
        desktop.expect(&want);

        let cabbie = Reported::spawn(device, start);
        assert_eq!(cabbie.grabbed(), 7);
        assert!(grabbed(&p, &kbd));
        kbd.scanned(KEY_A, 1);
        kbd.scanned(KEY_A, 0);
        let got = cabbie.until_release(KEY_A);
        // Nothing typed after the grab reached the desktop.
        assert_eq!(desktop.seen(), want);
        got
    };
    assert_no_leftovers(&p);
    got
}

/// The reviewer's probe P2: 30 events, then X's press as the 31st and
/// 32nd, so evdev's first read ends inside X's press frame.
#[test]
fn a_frame_cut_by_a_full_read_is_not_acted_on_after_the_grab() {
    if !device_test::enabled() {
        return;
    }
    assert_eq!(queue_then_type("cut", 7), [(KEY_A, 1), (KEY_A, 0)]);
}

/// The control: with one tap fewer, evdev's first read ends on a frame
/// boundary.
#[test]
fn a_queue_read_on_a_frame_boundary_is_not_acted_on_after_the_grab() {
    if !device_test::enabled() {
        return;
    }
    assert_eq!(queue_then_type("whole", 6), [(KEY_A, 1), (KEY_A, 0)]);
}
