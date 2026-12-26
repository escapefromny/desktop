//! One `SYN_REPORT` frame of a combo receiver's pointer events, carried
//! inline so forwarding it costs no allocation (keys.md, Constraints: the
//! hot path does not allocate).

use std::fmt;

use crate::daemon::RawEvent;

/// The most events a [`Frame`] holds. A mouse frame has at most the two
/// motion axes, four wheel axes and eight buttons; a longer one is
/// forwarded in pieces.
pub const FRAME_CAPACITY: usize = 16;

const EMPTY: RawEvent = RawEvent {
    kind: 0,
    code: 0,
    value: 0,
};

/// Up to [`FRAME_CAPACITY`] pointer events, in order.
#[derive(Clone, Copy)]
pub struct Frame {
    events: [RawEvent; FRAME_CAPACITY],
    len: usize,
}

impl Frame {
    /// An empty frame.
    pub const fn new() -> Self {
        Frame {
            events: [EMPTY; FRAME_CAPACITY],
            len: 0,
        }
    }

    /// Appends `ev`; returns false, changing nothing, when the frame is
    /// full.
    pub fn push(&mut self, ev: RawEvent) -> bool {
        if self.len == FRAME_CAPACITY {
            return false;
        }
        self.events[self.len] = ev;
        self.len += 1;
        true
    }

    pub fn as_slice(&self) -> &[RawEvent] {
        &self.events[..self.len]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl Default for Frame {
    fn default() -> Self {
        Frame::new()
    }
}

/// Too many events for one [`Frame`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FrameFull;

impl TryFrom<&[RawEvent]> for Frame {
    type Error = FrameFull;

    fn try_from(events: &[RawEvent]) -> Result<Self, FrameFull> {
        let mut frame = Frame::new();
        for &ev in events {
            if !frame.push(ev) {
                return Err(FrameFull);
            }
        }
        Ok(frame)
    }
}

/// Frames are equal when their events are; slots past the end do not
/// count.
impl PartialEq for Frame {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for Frame {}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(code: u16) -> RawEvent {
        RawEvent {
            kind: 2,
            code,
            value: 1,
        }
    }

    #[test]
    fn holds_events_in_order_up_to_its_capacity() {
        let mut f = Frame::default();
        assert!(f.is_empty());
        for code in 0..FRAME_CAPACITY as u16 {
            assert!(f.push(ev(code)));
        }
        assert_eq!(f.len(), FRAME_CAPACITY);
        assert!(!f.push(ev(99)), "full");
        let codes: Vec<u16> = f.as_slice().iter().map(|e| e.code).collect();
        assert_eq!(codes, (0..FRAME_CAPACITY as u16).collect::<Vec<_>>());
        f.clear();
        assert!(f.is_empty() && f.as_slice().is_empty());
    }

    #[test]
    fn equality_ignores_what_is_left_past_the_end() {
        let mut a = Frame::try_from(&[ev(1), ev(2)][..]).unwrap();
        a.clear();
        assert!(a.push(ev(3)));
        assert_eq!(a, Frame::try_from(&[ev(3)][..]).unwrap());
        assert_ne!(a, Frame::new());
        assert_eq!(format!("{a:?}"), format!("{:?}", [ev(3)]));
    }

    #[test]
    fn a_slice_longer_than_a_frame_does_not_fit() {
        let many = [ev(0); FRAME_CAPACITY + 1];
        assert_eq!(Frame::try_from(&many[..]), Err(FrameFull));
        let exact = [ev(0); FRAME_CAPACITY];
        assert_eq!(Frame::try_from(&exact[..]).unwrap().len(), FRAME_CAPACITY);
    }
}
