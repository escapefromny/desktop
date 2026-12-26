//! Grabbing a keyboard only once nothing on it is down (R-X-B-1).
//!
//! `EVIOCGRAB` sends no release to the device's other readers. A key or
//! button down at the moment cabbie grabs stays down on the desktop, and
//! its release then reaches only cabbie, so the desktop repeats the key
//! (or keeps dragging) until it is pressed again. So a keyboard is grabbed
//! only while its key state (`EVIOCGKEY`, which covers buttons too) is
//! empty. Until then its reader reads it ungrabbed and passes nothing on:
//! the desktop has those events, and cabbie acting on them as well would
//! type them twice.
//!
//! [`try_grab`] checks, grabs, and checks again: a key that went down
//! between the first check and the grab may have reached the desktop, so
//! the grab is let go of and the reader waits for that key's release too.
//!
//! The check after the grab also keeps cabbie from typing a key twice.
//! Events queued on cabbie's fd before the grab were queued for the desktop
//! as well. But the kernel answers `EVIOCGKEY` by dropping every key event
//! still queued on the fd that asked (`evdev_handle_get_val` in
//! `drivers/input/evdev.c` calls `__evdev_flush_queue(client, EV_KEY)`
//! under the client's buffer lock, so the state it returns and the queue
//! agree). So once the check after the grab finds nothing down, no key
//! from before the grab is left in the kernel's queue; that check must
//! stay. The flush cannot reach events evdev has already read into its own
//! buffer, so the caller makes sure that buffer holds no part of a frame:
//! at open nothing has been read yet, and a held keyboard's reader reads
//! the device dry first ([`crate::linux::drain`]).
//!
//! Races that remain, each over the microseconds between two ioctls:
//!
//! - Events of other types queued before the grab stay queued, and reach
//!   cabbie as well as the desktop: a combo receiver's pointer motion is
//!   forwarded a second time, once; scan codes (`EV_MSC`) and LED events
//!   are ignored.
//! - A key pressed and released between the grab and the check after it
//!   reaches neither: the grab kept it from the desktop and the check
//!   flushed it. A key pressed then and still down is let go of as above;
//!   the desktop then sees only its release, which is harmless.
//!
//! Earlier fixes dropped the queue's non-key events by their stamps, on an
//! fd switched to the monotonic clock (`EVIOCSCLOCKID`). The switch itself
//! queues `SYN_DROPPED`, and evdev's resync then dropped the first real
//! frame after the grab, losing a key press (R-FXB2-1); both are gone.
//!
//! The grab is asked for through a second fd ([`Grabbing`]). A grab
//! belongs to the open file, whichever of its fds asked for it, and lasts
//! until the last fd on that file is closed (`evdev_release`). So
//! [`Grabbing`] grabs through a [`RawDevice`] on a duplicate of the
//! device's fd, and closes that duplicate when it is done; the device's own
//! [`Device`] never knows it is grabbed, and closing it lets go. That
//! matters when the device goes away: `Drop for Device` lets go of a grab
//! the `Device` made itself, which then fails with `ENODEV`, and evdev
//! prints that failure to stderr from the device's thread. In 0.1.0 that
//! print blocked the thread for good, and the daemon waiting for it (B1
//! in the cabbie-0.1.1 plan). [`RawDevice`] has no `Drop` of its own.

use std::io;
use std::os::fd::AsFd;

use evdev::Device;
use evdev::raw_stream::RawDevice;

/// What [`try_grab`] needs from a device.
pub trait Grabbable {
    /// Whether any key or button on it is down now.
    fn any_down(&self) -> io::Result<bool>;
    fn grab(&mut self) -> io::Result<()>;
    fn ungrab(&mut self) -> io::Result<()>;
}

/// `device`, grabbed through a second fd (module docs). Dropping it
/// closes that fd and leaves the grab, if any, with `device`.
#[derive(Debug)]
pub struct Grabbing<'a> {
    device: &'a Device,
    grab: Option<RawDevice>,
}

impl<'a> Grabbing<'a> {
    pub fn new(device: &'a Device) -> Self {
        Grabbing { device, grab: None }
    }
}

impl Grabbable for Grabbing<'_> {
    fn any_down(&self) -> io::Result<bool> {
        Ok(self.device.get_key_state()?.iter().next().is_some())
    }
    fn grab(&mut self) -> io::Result<()> {
        let mut raw = RawDevice::from_fd(self.device.as_fd().try_clone_to_owned()?)?;
        raw.grab()?;
        self.grab = Some(raw);
        Ok(())
    }
    fn ungrab(&mut self) -> io::Result<()> {
        match self.grab.as_mut() {
            Some(raw) => raw.ungrab(),
            None => Ok(()),
        }
    }
}

/// Grabs `device` outright, whatever is down on it (tests holding a
/// device, and probing whether one is grabbed). The grab lasts until
/// `device` is closed.
pub fn grab(device: &Device) -> io::Result<()> {
    Grabbing::new(device).grab()
}

/// The result of [`try_grab`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attempt {
    /// Grabbed, and no key event from before the grab is left in the
    /// kernel's queue (evdev's own buffer is the caller's; module docs).
    Grabbed,
    /// Something is down; not grabbed.
    Held,
}

/// Grabs `device` if nothing on it is down; see the module docs. On an
/// error the device may still be grabbed: the caller drops it, which
/// releases the grab with the file.
pub fn try_grab(device: &mut impl Grabbable) -> io::Result<Attempt> {
    if device.any_down()? {
        return Ok(Attempt::Held);
    }
    device.grab()?;
    // Also flushes the key events queued before the grab (module docs).
    if device.any_down()? {
        device.ungrab()?;
        return Ok(Attempt::Held);
    }
    Ok(Attempt::Grabbed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device whose key state reads `down` in turn (then up), and which
    /// logs what was done to it.
    #[derive(Default)]
    struct Fake {
        down: std::cell::RefCell<Vec<io::Result<bool>>>,
        grab: Option<io::ErrorKind>,
        ungrab: Option<io::ErrorKind>,
        log: Vec<&'static str>,
        grabbed: bool,
    }

    impl Fake {
        fn reading(down: Vec<io::Result<bool>>) -> Fake {
            Fake {
                down: down.into(),
                ..Fake::default()
            }
        }
    }

    impl Grabbable for Fake {
        fn any_down(&self) -> io::Result<bool> {
            let mut down = self.down.borrow_mut();
            if down.is_empty() {
                Ok(false)
            } else {
                down.remove(0)
            }
        }
        fn grab(&mut self) -> io::Result<()> {
            self.log.push("grab");
            match self.grab {
                Some(kind) => Err(kind.into()),
                None => {
                    self.grabbed = true;
                    Ok(())
                }
            }
        }
        fn ungrab(&mut self) -> io::Result<()> {
            self.log.push("ungrab");
            match self.ungrab {
                Some(kind) => Err(kind.into()),
                None => {
                    self.grabbed = false;
                    Ok(())
                }
            }
        }
    }

    #[test]
    fn nothing_down_grabs_at_once() {
        let mut dev = Fake::default();
        assert_eq!(try_grab(&mut dev).unwrap(), Attempt::Grabbed);
        assert_eq!(dev.log, ["grab"]);
        assert!(dev.grabbed);
    }

    #[test]
    fn the_key_state_is_read_again_after_the_grab() {
        // Two reads: before the grab, and after it (the one that flushes
        // the queued keys). A third would come from the next attempt.
        let mut dev = Fake::reading(vec![Ok(false), Ok(false), Ok(true)]);
        assert_eq!(try_grab(&mut dev).unwrap(), Attempt::Grabbed);
        assert_eq!(dev.down.borrow().len(), 1, "both checks ran");
    }

    #[test]
    fn a_key_down_is_not_grabbed() {
        let mut dev = Fake::reading(vec![Ok(true)]);
        assert_eq!(try_grab(&mut dev).unwrap(), Attempt::Held);
        assert!(dev.log.is_empty(), "{:?}", dev.log);
    }

    #[test]
    fn a_key_that_went_down_around_the_grab_lets_go_again() {
        let mut dev = Fake::reading(vec![Ok(false), Ok(true)]);
        assert_eq!(try_grab(&mut dev).unwrap(), Attempt::Held);
        assert_eq!(dev.log, ["grab", "ungrab"]);
        assert!(!dev.grabbed);
    }

    #[test]
    fn a_busy_device_reports_busy() {
        let mut dev = Fake {
            grab: Some(io::ErrorKind::ResourceBusy),
            ..Fake::default()
        };
        let e = try_grab(&mut dev).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::ResourceBusy);
        assert!(!dev.grabbed);
    }

    #[test]
    fn errors_reading_the_key_state_or_letting_go_are_reported() {
        let mut dev = Fake::reading(vec![Err(io::ErrorKind::Other.into())]);
        assert!(try_grab(&mut dev).is_err());
        assert!(dev.log.is_empty());
        // After the grab: the caller drops the device, which lets go.
        let mut dev = Fake::reading(vec![Ok(false), Err(io::ErrorKind::Other.into())]);
        assert!(try_grab(&mut dev).is_err());
        assert_eq!(dev.log, ["grab"]);
        let mut dev = Fake {
            ungrab: Some(io::ErrorKind::Other),
            ..Fake::reading(vec![Ok(false), Ok(true)])
        };
        assert!(try_grab(&mut dev).is_err());
        assert_eq!(dev.log, ["grab", "ungrab"]);
    }
}
