//! Events queued on cabbie's own fd before it grabs a keyboard (R-FXB2-1,
//! R-FXB3-2).
//!
//! The desktop reads every keyboard too, so whatever was queued on cabbie's
//! fd before the grab was queued for the desktop as well. The kernel
//! flushes the queued key events of an fd that asks for its key state
//! (`EVIOCGKEY`), which `try_grab` does just after the grab; nothing else
//! may disturb the frames that follow. Each test goes through the backend's
//! own open path (`backend::open_device`, or the `open` and `start` it is
//! made of, with events queued between them), so a change there shows
//! here.

use std::time::{Duration, SystemTime};

use cabbie_devices::Mode;
use cabbie_devices::daemon::Opened;
use cabbie_devices::linux::backend::{open_device, start};
use cabbie_devices::linux::device_test;
use cabbie_devices::linux::open::open;
use cabbie_devices::linux::reader::Start;
use cabbie_devices::linux::sysfs::Roots;
use cabbie_devices::linux::translate::Kind;

use crate::reported::Reported;
use crate::support::*;

const KEY_A: u16 = 30;
const KEY_X: u16 = 45;
const KEY_LEFTSHIFT: u16 = 42;

const KEYBOARD: Kind = Kind::Keyboard {
    forward_pointer: false,
};

/// Opens `kbd` the way cabbie does, without a grab, and lets `queue` put
/// events on it, which the desktop stand-in waits for: by then they are
/// queued on cabbie's fd as well, since the kernel hands each event to
/// every open fd at once. Then starts it as the backend does, which grabs
/// it, and starts its reader.
fn grab_after(
    p: &cabbie_devices::TestPrefix,
    kbd: &mut SourceDevice,
    queue: impl FnOnce(&mut SourceDevice, &OutputReader),
) -> (Reported, OutputReader) {
    let mode = Mode::Test(p.clone());
    let mut device = open(&Roots::default(), &kbd.event, &mode, false).unwrap();
    let desktop = OutputReader::desktop(p, kbd);
    queue(kbd, &desktop);
    let (start, opened) = start(&mut device, KEYBOARD, &mut 0).unwrap();
    assert_eq!(start, Start::Grabbed);
    assert!(matches!(opened, Opened::Ready(Some(_))), "{opened:?}");
    (Reported::spawn(device, start), desktop)
}

/// The reviewer's probe P1: a key pressed and released just before the
/// grab, then the first key typed after it. Both its press and its release
/// reach cabbie. (Switching the fd's clock with events queued, as an
/// earlier fix did, queues `SYN_DROPPED`, and evdev then drops that first
/// frame.)
#[test]
fn the_first_key_after_a_grab_keeps_its_press() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("first");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let (cabbie, _desktop) = grab_after(&p, &mut kbd, |kbd, desktop| {
            kbd.key(KEY_X, 1);
            kbd.key(KEY_X, 0);
            desktop.expect(&[(EV_KEY, KEY_X, 1), (EV_KEY, KEY_X, 0)]);
        });
        assert!(grabbed(&p, &kbd));
        kbd.key(KEY_A, 1);
        thread_sleep_ms(50);
        kbd.key(KEY_A, 0);
        assert_eq!(cabbie.until_release(KEY_A), [(KEY_A, 1), (KEY_A, 0)]);
    }
    assert_no_leftovers(&p);
}

/// The backend's whole open path leaves the fd on the kernel's default,
/// realtime, clock. Switching it (`EVIOCSCLOCKID`) is what queued the
/// `SYN_DROPPED` above; the kernel does that only when events are queued,
/// which a test cannot arrange inside `open_device`, so the clock itself
/// is checked: a monotonic stamp read as wall-clock time is decades off.
#[test]
fn the_open_path_leaves_the_clock_alone() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("clock");
    {
        let mut kbd = SourceDevice::keyboard(&p, "kbd");
        let mode = Mode::Test(p.clone());
        let (mut device, start, opened) =
            open_device(&Roots::default(), &kbd.event, &mode, KEYBOARD, &mut 0).unwrap();
        assert_eq!(start, Start::Grabbed);
        assert!(matches!(opened, Opened::Ready(Some(_))), "{opened:?}");
        assert!(grabbed(&p, &kbd));
        kbd.key(KEY_A, 1);
        let before = SystemTime::now();
        let press = device
            .fetch_events()
            .unwrap()
            .find(|e| e.event_type().0 == EV_KEY)
            .expect("no key event");
        assert_eq!((press.code(), press.value()), (KEY_A, 1));
        let skew = match before.duration_since(press.timestamp()) {
            Ok(d) => d,
            Err(e) => e.duration(),
        };
        assert!(skew < Duration::from_secs(60), "stamp {skew:?} off");
        kbd.key(KEY_A, 0);
    }
    assert_no_leftovers(&p);
}

/// Keys typed just before the grab, with the scan codes a real keyboard
/// sends alongside: the desktop has them, and cabbie acts on none of them.
/// The scan codes stay queued (only key events are flushed) and are
/// ignored.
#[test]
fn keys_queued_before_a_grab_are_not_typed_twice() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("twice");
    {
        let mut kbd = SourceDevice::scanning_keyboard(&p, "kbd");
        // A Shift-X chord, then X four times: 36 events with their scan
        // codes and reports, well inside the kernel's per-fd queue.
        let mut typed = vec![
            (KEY_LEFTSHIFT, 1),
            (KEY_X, 1),
            (KEY_X, 0),
            (KEY_LEFTSHIFT, 0),
        ];
        for _ in 0..4 {
            typed.extend([(KEY_X, 1), (KEY_X, 0)]);
        }
        let want: Vec<_> = typed.iter().map(|&(c, v)| (EV_KEY, c, v)).collect();
        let (cabbie, desktop) = grab_after(&p, &mut kbd, |kbd, desktop| {
            for &(code, value) in &typed {
                kbd.scanned(code, value);
            }
            desktop.expect(&want);
        });
        kbd.scanned(KEY_A, 1);
        kbd.scanned(KEY_A, 0);
        assert_eq!(cabbie.until_release(KEY_A), [(KEY_A, 1), (KEY_A, 0)]);
        // The desktop saw each queued key once, and none of cabbie's: the
        // keyboard is grabbed.
        assert_eq!(desktop.seen(), want);
    }
    assert_no_leftovers(&p);
}

fn thread_sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
