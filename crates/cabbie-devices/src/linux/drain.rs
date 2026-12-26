//! Reading a held keyboard dry before its deferred grab (R-FXB3-1).
//!
//! A keyboard that had something down at open is read ungrabbed until
//! nothing is ([`crate::linux::reader`]). Its reader then grabs it with
//! [`crate::linux::grab::try_grab`], whose check after the grab flushes
//! the key events still queued in the kernel. That flush cannot reach
//! events already read into evdev's own buffer: evdev reads at most its
//! buffer's room at a time (32 events on a fresh device), the kernel's
//! `evdev_read` stops when that room is full even in the middle of a
//! frame, and evdev keeps the frame's first part until a later read
//! completes it. A grab then would let the kernel flush the frame's key
//! release while cabbie went on to act on the press it already had: a
//! stuck key.
//!
//! So before that grab the reader [`drain`]s the device: it reads until the
//! kernel has nothing left (`EAGAIN`; the fd is non-blocking), passing
//! nothing on, and grabs only then ([`Drained::ready`]). A read returns
//! events only up to the end of the last whole frame queued, and one that
//! stopped mid-frame because evdev's room was full leaves the rest of that
//! frame queued, so the next read cannot find nothing. A read that finds
//! nothing therefore means evdev holds no part of a frame, and every key
//! event not yet read is in the kernel's queue, where the check flushes
//! it. (If the kernel's queue overflows meanwhile, it drops what is queued
//! and marks the loss with `SYN_DROPPED`; evdev then drops the cut frame
//! itself.)
//!
//! The drain is bounded: a device that streams without pause (a combo
//! receiver's 1 kHz motion) might have one more frame queued by the time
//! each read returns. After [`MAX_READS`] reads without `EAGAIN` the
//! reader does not grab, and tries again at its next wake-up, which comes
//! at once while events are queued; until then the device is read
//! ungrabbed, as before. Each read takes microseconds, and the kernel's
//! queue for a keyboard holds at most a few hundred events (eight frames'
//! worth, at least 64), which [`MAX_READS`] reads of 32 or more drain
//! whole, so the bound is reached only while events arrive about as fast
//! as they are read. Nothing here blocks: the drain stops at `EAGAIN`, and
//! it runs on the device's own thread, after cabbie has started.
//!
//! The grab at open needs no drain: `Device::open` only asks the kernel
//! about the device (ioctls) and reads no event, so evdev's buffer is
//! empty and every queued event is in the kernel's queue.

use std::io;

use evdev::Device;

use crate::linux::translate::{EV_SYN, SYN_REPORT};

/// The most reads one drain makes before it gives up for this wake-up.
pub const MAX_READS: usize = 16;

/// A device that can be read a batch at a time.
pub trait Batches {
    /// Reads one batch and consumes every event of it. Returns whether it
    /// held a `SYN_REPORT`; `WouldBlock` when nothing was queued.
    fn batch(&mut self) -> io::Result<bool>;
}

impl Batches for Device {
    fn batch(&mut self) -> io::Result<bool> {
        let mut synced = false;
        for e in self.fetch_events()? {
            synced |= e.event_type().0 == EV_SYN && e.code() == SYN_REPORT;
        }
        Ok(synced)
    }
}

/// What a [`drain`] read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Drained {
    /// A `SYN_REPORT` was read: a frame ended.
    pub synced: bool,
    /// The last read found nothing queued, so evdev holds no part of a
    /// frame (module docs).
    pub empty: bool,
}

impl Drained {
    /// Whether the deferred grab may come now: a frame ended, and evdev
    /// holds no part of another.
    pub fn ready(self) -> bool {
        self.synced && self.empty
    }
}

/// Reads `device` until nothing is queued, or [`MAX_READS`] times,
/// consuming every event.
pub fn drain(device: &mut impl Batches) -> io::Result<Drained> {
    let mut synced = false;
    for _ in 0..MAX_READS {
        match device.batch() {
            Ok(s) => synced |= s,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                return Ok(Drained {
                    synced,
                    empty: true,
                });
            }
            Err(e) => return Err(e),
        }
    }
    Ok(Drained {
        synced,
        empty: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that answers reads from `reads` in turn (then
    /// `WouldBlock`), and counts them.
    #[derive(Default)]
    struct Fake {
        reads: Vec<io::Result<bool>>,
        /// Answers reads forever: a device that never pauses.
        streaming: bool,
        count: usize,
    }

    impl Fake {
        fn reading(reads: Vec<io::Result<bool>>) -> Fake {
            Fake {
                reads,
                ..Fake::default()
            }
        }
    }

    impl Batches for Fake {
        fn batch(&mut self) -> io::Result<bool> {
            self.count += 1;
            if self.streaming {
                Ok(true)
            } else if self.reads.is_empty() {
                Err(io::ErrorKind::WouldBlock.into())
            } else {
                self.reads.remove(0)
            }
        }
    }

    #[test]
    fn a_drain_reads_until_nothing_is_queued() {
        let mut dev = Fake::reading(vec![Ok(false), Ok(true), Ok(false)]);
        let d = drain(&mut dev).unwrap();
        assert_eq!(
            d,
            Drained {
                synced: true,
                empty: true
            }
        );
        assert_eq!(dev.count, 4);
    }

    #[test]
    fn a_drain_with_nothing_queued_is_empty_and_unsynced() {
        let mut dev = Fake::default();
        let d = drain(&mut dev).unwrap();
        assert_eq!(
            d,
            Drained {
                synced: false,
                empty: true
            }
        );
        assert_eq!(dev.count, 1);
    }

    #[test]
    fn a_drain_stops_after_max_reads_on_a_device_that_never_pauses() {
        let mut dev = Fake {
            streaming: true,
            ..Fake::default()
        };
        let d = drain(&mut dev).unwrap();
        assert_eq!(
            d,
            Drained {
                synced: true,
                empty: false
            }
        );
        assert_eq!(dev.count, MAX_READS);
    }

    #[test]
    fn a_drain_that_ends_on_the_last_allowed_read_is_empty() {
        let reads = |n: usize| Fake::reading((0..n).map(|_| Ok(false)).collect());
        // MAX_READS reads with data: the bound is hit before WouldBlock.
        let mut dev = reads(MAX_READS);
        assert!(!drain(&mut dev).unwrap().empty);
        assert_eq!(dev.count, MAX_READS);
        // One fewer: the last allowed read is the one that finds nothing.
        let d = drain(&mut reads(MAX_READS - 1)).unwrap();
        assert_eq!(
            d,
            Drained {
                synced: false,
                empty: true
            }
        );
    }

    #[test]
    fn a_read_error_ends_the_drain() {
        let mut dev = Fake::reading(vec![Ok(true), Err(io::ErrorKind::Other.into()), Ok(true)]);
        assert_eq!(drain(&mut dev).unwrap_err().kind(), io::ErrorKind::Other);
        assert_eq!(dev.count, 2);
    }

    #[test]
    fn only_a_drain_that_read_a_frame_and_ended_empty_is_ready() {
        let ready = |synced, empty| Drained { synced, empty }.ready();
        assert!(ready(true, true));
        assert!(!ready(false, true), "no frame ended");
        assert!(!ready(true, false), "evdev may hold part of a frame");
        assert!(!ready(false, false));
    }
}
