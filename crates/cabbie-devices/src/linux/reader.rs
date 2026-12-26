//! One thread per open device: it reads events, translates them, and sends
//! the result to the daemon.
//!
//! The thread waits in `poll` on its device and on a wake pipe. Dropping
//! the [`Reader`] closes the pipe's write end, which wakes the thread; it
//! then drops the device, which releases a grab and closes the node, and
//! exits. Commands (LED state for a grabbed keyboard) go over a channel,
//! with one byte on the pipe to wake the thread.
//!
//! A keyboard that had a key or button down when it was opened starts
//! [`Start::Held`]: the thread reads it without a grab, passes nothing on,
//! and grabs it at the first `SYN_REPORT` after which nothing is down
//! ([`crate::linux::grab`]). Before that grab it reads the device until
//! nothing is queued, so evdev's own buffer holds no part of a frame
//! ([`crate::linux::drain`]). Every event read after a grab, at open or
//! deferred, is acted on: no key event from before the grab is left, since
//! evdev's buffer held none of them and the grab's check flushed the
//! kernel's queue (see [`crate::linux::grab`] for what else may be queued).
//!
//! A device that goes away ends its thread, which reports it as unplugged
//! (`thread`). Dropping a [`Reader`] waits for its thread at most
//! [`STOP_TIMEOUT`] (`stop`).

use std::io::{self, PipeWriter, Write};
use std::sync::mpsc::{self, Sender};

use cabbie_core::DeviceId;
use evdev::{Device, LedCode};

use crate::daemon::{Leds, Notify};
use crate::linux::translate::Kind;

mod stop;
mod thread;

pub use stop::STOP_TIMEOUT;
use stop::Worker;
use thread::Thread;

/// `LED_NUML`.
const LED_NUML: u16 = 0;
/// `LED_CAPSL`.
const LED_CAPSL: u16 = 1;

enum Cmd {
    Leds { numlock: bool, capslock: bool },
}

/// How a device's thread starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    /// A pointer, read without a grab.
    Watch,
    /// A grabbed keyboard.
    Grabbed,
    /// A keyboard with something down, not grabbed yet; it reports the
    /// grab with `serial`.
    Held { serial: u64 },
}

/// A keyboard's Num Lock and Caps Lock LEDs, if it can say.
pub fn leds(device: &Device) -> Option<Leds> {
    device.get_led_state().ok().map(|s| Leds {
        numlock: s.contains(LedCode::LED_NUML),
        capslock: s.contains(LedCode::LED_CAPSL),
    })
}

/// A running device thread. Dropping it stops the thread and closes the
/// device, waiting at most [`STOP_TIMEOUT`] for it (`stop`).
#[derive(Debug)]
pub struct Reader {
    dev: DeviceId,
    cmds: Sender<Cmd>,
    wake: Option<PipeWriter>,
    thread: Option<Worker>,
}

impl Reader {
    /// Starts the thread for `device`, which is already open, and grabbed
    /// as `start` says.
    pub fn spawn(
        device: Device,
        dev: DeviceId,
        kind: Kind,
        start: Start,
        notify: Notify,
    ) -> io::Result<Reader> {
        device.set_nonblocking(true)?;
        let (wake_rx, wake_tx) = io::pipe()?;
        let (cmds, cmd_rx) = mpsc::channel();
        let thread = Worker::spawn(format!("cabbie-dev-{}", dev.0), move || {
            let mut t = Thread {
                device,
                dev,
                start,
                notify,
            };
            t.run(kind, wake_rx, cmd_rx);
            // Dropping `t` closes the device, which releases its grab.
        })?;
        Ok(Reader {
            dev,
            cmds,
            wake: Some(wake_tx),
            thread: Some(thread),
        })
    }

    /// Sets the keyboard's Num Lock and Caps Lock LEDs. cabbie's grab keeps
    /// the desktop from setting them itself.
    pub fn set_leds(&mut self, numlock: bool, capslock: bool) {
        if self.cmds.send(Cmd::Leds { numlock, capslock }).is_ok()
            && let Some(w) = &mut self.wake
        {
            let _ = w.write_all(&[1]);
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.wake = None;
        if let Some(t) = self.thread.take()
            && !t.stop(STOP_TIMEOUT)
        {
            log::warn!(
                "device {}: its thread did not stop within {STOP_TIMEOUT:?}; leaving it to stop on its own",
                self.dev.0
            );
        }
    }
}
