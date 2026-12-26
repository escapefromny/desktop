//! A device thread's loop, and how it ends when its device does.
//!
//! A device that goes away (a USB disconnect, a uinput device destroyed:
//! both unregister it, and evdev hangs up every fd open on it) wakes the
//! thread with `POLLERR | POLLHUP`, and every read or ioctl on it fails
//! with `ENODEV` from then on, grabbed or not; the events still queued
//! cannot be read. The thread then stops reading and reports
//! [`DeviceMsg::Unplugged`], which the daemon handles as the device's
//! removal, whether or not the hotplug watcher's removal comes too. Any
//! other failure is reported as [`DeviceMsg::Gone`].
//!
//! The thread reports a hangup it sees, including one seen in the same poll
//! as the wake pipe's EOF: the daemon can handle the hotplug removal, and
//! drop the [`Reader`](super::Reader), before the woken thread runs, and
//! the hangup is looked at first ([`woken`]). A late report cannot reach
//! another device's record, since a [`DeviceId`] is never reused. But the
//! kernel removes the device's node before it hangs up the fds open on it,
//! so the Reader can be dropped before there is a hangup to see; the thread
//! then ends silently, as it does for a Reader dropped while its device is
//! still there (disable, reapply, shutdown), and the hotplug removal has
//! done the work.

use std::io::{self, PipeReader, Read};
use std::os::fd::AsFd;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use cabbie_core::DeviceId;
use evdev::{Device, InputEvent};
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};

use super::{Cmd, LED_CAPSL, LED_NUML, Start, leds};
use crate::daemon::{DeviceMsg, Notify, RawEvent};
use crate::facts::EV_LED;
use crate::linux::drain::drain;
use crate::linux::grab::{Attempt, Grabbing, try_grab};
use crate::linux::translate::{EV_SYN, Kind, SYN_REPORT, Translator};

/// Why a device thread stopped reading its device.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum End {
    /// The device went away.
    Unplugged,
    /// Anything else, with the error.
    Failed(String),
}

impl End {
    /// What the thread reports for it.
    pub fn report(self, dev: DeviceId) -> DeviceMsg {
        match self {
            End::Unplugged => DeviceMsg::Unplugged { dev },
            End::Failed(error) => DeviceMsg::Gone { dev, error },
        }
    }
}

/// Whether the device's poll result ends the thread: evdev hangs up a
/// device that went away with `POLLERR | POLLHUP`; `POLLNVAL` is an fd that
/// is not open, which only a bug could cause. Either way nothing more can
/// be read, and polling again would return at once, for ever.
pub fn hangup(revents: PollFlags) -> Option<End> {
    if revents.contains(PollFlags::POLLNVAL) {
        Some(End::Failed("the device's fd is not open (POLLNVAL)".into()))
    } else if revents.intersects(PollFlags::POLLERR | PollFlags::POLLHUP) {
        Some(End::Unplugged)
    } else {
        None
    }
}

/// What one poll's result asks of the thread.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Woken {
    /// The device ended ([`hangup`]), whatever the wake pipe says.
    Ended(End),
    /// Which of the wake pipe and the device have something to read.
    Ready { wake: bool, device: bool },
}

/// Classifies one poll's result: the device's hangup comes before the wake
/// pipe, so a hangup seen in the same poll as the wake pipe's EOF is
/// reported, not taken for the Reader's drop (the module doc).
pub fn woken(device: PollFlags, wake: PollFlags) -> Woken {
    match hangup(device) {
        Some(end) => Woken::Ended(end),
        None => Woken::Ready {
            wake: !wake.is_empty(),
            device: !device.is_empty(),
        },
    }
}

/// What a failed read or ioctl on the device means: `ENODEV` is a device
/// that went away.
pub fn ended_by(e: &io::Error) -> End {
    if e.raw_os_error() == Some(Errno::ENODEV as i32) {
        End::Unplugged
    } else {
        End::Failed(e.to_string())
    }
}

/// The thread's own state.
pub struct Thread {
    pub device: Device,
    pub dev: DeviceId,
    pub start: Start,
    pub notify: Notify,
}

impl Thread {
    /// Reads until the [`Reader`](super::Reader) is dropped, the daemon is
    /// gone, or the device ends ([`End`], reported first).
    pub fn run(&mut self, kind: Kind, mut wake: PipeReader, cmds: Receiver<Cmd>) {
        let dev = self.dev;
        let mut translator = Translator::new(dev, kind);
        let mut out = Vec::with_capacity(16);
        loop {
            let woke = {
                let mut fds = [
                    PollFd::new(self.device.as_fd(), PollFlags::POLLIN),
                    PollFd::new(wake.as_fd(), PollFlags::POLLIN),
                ];
                match poll(&mut fds, PollTimeout::NONE) {
                    Ok(_) => {}
                    Err(Errno::EINTR) => continue,
                    Err(e) => return self.end(End::Failed(e.to_string())),
                }
                let revents = |fd: &PollFd| fd.revents().unwrap_or(PollFlags::empty());
                woken(revents(&fds[0]), revents(&fds[1]))
            };
            let (wake_ready, device_ready) = match woke {
                Woken::Ended(end) => return self.end(end),
                Woken::Ready { wake, device } => (wake, device),
            };
            if wake_ready {
                let mut byte = [0u8; 64];
                match wake.read(&mut byte) {
                    Ok(0) | Err(_) => return, // the Reader was dropped
                    Ok(_) => {}
                }
                for Cmd::Leds { numlock, capslock } in cmds.try_iter() {
                    self.set_leds(numlock, capslock);
                }
            }
            if !device_ready {
                continue;
            }
            let now = Instant::now();
            if let Start::Held { serial } = self.start {
                if self.wait_for_release(serial) {
                    continue;
                }
                return;
            }
            let failed = match self.device.fetch_events() {
                Ok(events) => {
                    for e in events {
                        let raw = RawEvent {
                            kind: e.event_type().0,
                            code: e.code(),
                            value: e.value(),
                        };
                        translator.feed(raw, now, &mut out);
                    }
                    None
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
                Err(e) => Some(ended_by(&e)),
            };
            if let Some(end) = failed {
                return self.end(end);
            }
            for msg in out.drain(..) {
                if !(self.notify)(msg) {
                    return; // the daemon is gone
                }
            }
        }
    }

    /// Reports why the device ended; the thread then stops.
    fn end(&self, end: End) {
        (self.notify)(end.report(self.dev));
    }

    /// Writes the LEDs of a grabbed keyboard. A keyboard not grabbed yet
    /// is the desktop's to set.
    fn set_leds(&mut self, numlock: bool, capslock: bool) {
        if self.start != Start::Grabbed {
            return;
        }
        let leds = [
            InputEvent::new(EV_LED, LED_NUML, i32::from(numlock)),
            InputEvent::new(EV_LED, LED_CAPSL, i32::from(capslock)),
            InputEvent::new(EV_SYN, SYN_REPORT, 0),
        ];
        if let Err(e) = self.device.send_events(&leds) {
            log::debug!("device {}: setting LEDs failed: {e}", self.dev.0);
        }
    }

    /// Reads a held keyboard's events, which the desktop has, without
    /// passing them on, and grabs it once a frame ends with nothing down
    /// and nothing is left to read ([`drain`]). Returns whether
    /// the thread goes on.
    fn wait_for_release(&mut self, serial: u64) -> bool {
        let dev = self.dev;
        match drain(&mut self.device) {
            Ok(drained) if drained.ready() => {}
            Ok(_) => return true,
            Err(e) => {
                self.end(ended_by(&e));
                return false;
            }
        }
        // Nothing from before the grab is in evdev's buffer now; the grab's
        // check flushes the keys still queued in the kernel. Other events
        // queued then reach cabbie as well as the desktop
        // (crate::linux::grab).
        let msg = match try_grab(&mut Grabbing::new(&self.device)) {
            Ok(Attempt::Held) => return true,
            Ok(Attempt::Grabbed) => {
                self.start = Start::Grabbed;
                let leds = leds(&self.device);
                DeviceMsg::Grabbed { dev, serial, leds }
            }
            Err(e) if ended_by(&e) == End::Unplugged => {
                self.end(End::Unplugged);
                return false;
            }
            Err(e) => {
                let busy = e.kind() == io::ErrorKind::ResourceBusy;
                let error = e.to_string();
                (self.notify)(DeviceMsg::GrabFailed {
                    dev,
                    serial,
                    busy,
                    error,
                });
                return false;
            }
        };
        (self.notify)(msg)
    }
}

#[cfg(test)]
mod tests;
