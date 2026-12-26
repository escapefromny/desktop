//! A grabbed keyboard that goes away with a key held, as the Keychron K3
//! did on labpc when it dropped off USB (B1), and SIGTERM after that (B2).
//! Both run as `cabbie serve` runs, in a child process (`child.rs`). The
//! reader's own report of the unplug is checked on a reader run without
//! the daemon (`reported.rs`): under the daemon, the hotplug removal can
//! drop the reader before evdev hangs the device up, since the kernel
//! removes the node first, and the thread then ends silently.
//!
//! Destroying a uinput device unplugs it the way a USB disconnect does:
//! both unregister the input device, so evdev marks it dead and hangs up
//! every fd open on it. A grabbed fd then polls `POLLERR | POLLHUP` and
//! reads, ungrabs and asks for key state with `ENODEV`, as on labpc.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use cabbie_core::DeviceId;
use cabbie_devices::Mode;
use cabbie_devices::daemon::{Control, DeviceMsg, DeviceState, Event, Opened};
use cabbie_devices::linux::backend::open_device;
use cabbie_devices::linux::device_test;
use cabbie_devices::linux::reader::Start;
use cabbie_devices::linux::sysfs::Roots;
use cabbie_devices::linux::translate::Kind;
use cabbie_devices::serve::ServeEvent;
use signal_hook::consts::SIGTERM;
use signal_hook::iterator::Signals;

use crate::child::{self, Child, logged, say};
use crate::reported::Reported;
use crate::support::*;

const KEY_A: u16 = 30;
const KEY_B: u16 = 48;

/// How long a child may take, start to finish.
const CHILD_TIMEOUT: Duration = Duration::from_secs(60);

/// keys.md, Lifecycle: SIGTERM releases everything and exits; the plan
/// allows 2 s after a grabbed device went away.
const SIGTERM_EXIT: Duration = Duration::from_secs(2);

const REGRABBED: &str =
    "unplugged::a_grabbed_keyboard_unplugged_mid_key_is_released_removed_and_grabbed_again";
const SIGTERM_TEST: &str =
    "unplugged::sigterm_after_a_grabbed_keyboard_is_unplugged_exits_within_two_seconds";

/// Starts cabbie as `cabbie serve` runs it (holding stderr), with a SIGTERM
/// watcher that logs and shuts down as `cabbie serve`'s does.
fn start(p: &cabbie_devices::TestPrefix) -> Cabbie {
    let (tx, rx) = mpsc::channel::<ServeEvent>();
    let mut signals = Signals::new([SIGTERM]).unwrap();
    let signal_tx = tx.clone();
    thread::Builder::new()
        .name("cabbie-signals".into())
        .spawn(move || {
            if signals.forever().next().is_some() {
                log::info!("SIGTERM: shutting down");
                let _ = signal_tx.send(Event::Control(Control::Shutdown("SIGTERM".into())));
            }
        })
        .unwrap();
    Cabbie::spawn(p, Cabbie::options(p, ""), (tx, rx), true)
}

/// Grabs a USB keyboard, holds A on it and unplugs it; checks that A's
/// release is emitted. Returns the keyboard's name and event node.
fn unplug_holding_a(p: &cabbie_devices::TestPrefix, cabbie: &Cabbie) -> (String, String) {
    let mut kbd = SourceDevice::usb_keyboard(p, "kbd");
    assert!(eventually(
        || cabbie.state(&kbd) == Some(DeviceState::Grabbed)
    ));
    assert!(grabbed(p, &kbd));
    let out = OutputReader::open(p, "keyboard");
    kbd.key(KEY_A, 1);
    out.expect(&[(EV_KEY, KEY_A, 1)]);
    let (name, event) = (kbd.name.clone(), kbd.event.clone());
    drop(kbd);
    out.expect(&[(EV_KEY, KEY_A, 1), (EV_KEY, KEY_A, 0)]);
    (name, event)
}

/// A grabbed USB keyboard's reader, run without the daemon so nothing drops
/// it early, sees its device unplugged with A held: it reports
/// [`DeviceMsg::Unplugged`], not a failure, and ends, closing the device.
#[test]
fn a_grabbed_keyboards_reader_reports_its_unplug() {
    if !device_test::enabled() {
        return;
    }
    let p = prefix("ends");
    {
        let mut kbd = SourceDevice::usb_keyboard(&p, "kbd");
        let mode = Mode::Test(p.clone());
        let kind = Kind::Keyboard {
            forward_pointer: false,
        };
        let (device, start, opened) =
            open_device(&Roots::default(), &kbd.event, &mode, kind, &mut 0).unwrap();
        assert_eq!(start, Start::Grabbed);
        assert!(matches!(opened, Opened::Ready(Some(_))), "{opened:?}");
        let reader = Reported::spawn(device, start);
        assert!(grabbed(&p, &kbd));
        kbd.key(KEY_A, 1);
        assert_eq!(reader.until_press(KEY_A), [(KEY_A, 1)]);
        let event = kbd.event.clone();
        drop(kbd);
        assert_eq!(reader.ended(), DeviceMsg::Unplugged { dev: DeviceId(1) });
        assert!(
            eventually(|| !child::holds_removed(&event)),
            "{event} is still open"
        );
    }
    assert_no_leftovers(&p);
}

#[test]
fn a_grabbed_keyboard_unplugged_mid_key_is_released_removed_and_grabbed_again() {
    if !device_test::enabled() {
        return;
    }
    if !child::is_child() {
        Child::spawn(REGRABBED).passes(CHILD_TIMEOUT);
        return;
    }
    child::setup();
    let p = prefix("gone");
    {
        let cabbie = start(&p);
        let (name, event) = unplug_holding_a(&p, &cabbie);
        // The removal is logged and the keyboard leaves the records that
        // `Status` reports.
        let removed = format!("{name} ({event}) removed");
        assert!(eventually(|| logged(&removed)), "never logged {removed:?}");
        // Its thread ended and closed it.
        assert!(
            eventually(|| !child::holds_removed(&event)),
            "{event} is still open"
        );
        assert!(eventually(|| cabbie
            .records()
            .0
            .iter()
            .all(|r| r.facts.name != name)));
        // Plugged in again with the same name and ID: grabbed again, and
        // typed through.
        let mut kbd = SourceDevice::usb_keyboard(&p, "kbd");
        assert_eq!(kbd.name, name);
        assert!(eventually(
            || cabbie.state(&kbd) == Some(DeviceState::Grabbed)
        ));
        assert!(grabbed(&p, &kbd));
        let out = OutputReader::open(&p, "keyboard");
        kbd.key(KEY_B, 1);
        kbd.key(KEY_B, 0);
        out.expect(&[(EV_KEY, KEY_B, 1), (EV_KEY, KEY_B, 0)]);
        assert_eq!(cabbie.stop().unwrap(), "test");
    }
    assert_no_leftovers(&p);
}

#[test]
fn sigterm_after_a_grabbed_keyboard_is_unplugged_exits_within_two_seconds() {
    if !device_test::enabled() {
        return;
    }
    if !child::is_child() {
        let mut child = Child::spawn(SIGTERM_TEST);
        child.wait_line("unplugged", CHILD_TIMEOUT);
        child.terminate();
        let status = child.wait_exit(SIGTERM_EXIT);
        assert!(status.success(), "{status}:\n{}", child.transcript());
        return;
    }
    child::setup();
    let p = prefix("sigterm");
    {
        let cabbie = start(&p);
        unplug_holding_a(&p, &cabbie);
        say("unplugged");
        let why = cabbie.join().expect("the daemon did not panic");
        assert_eq!(why.unwrap(), "SIGTERM");
    }
    assert_no_leftovers(&p);
}
