//! Tells the host what shape the dock has, for what it puts behind it.
use gpui::{Bounds, Pixels};

use crate::protocol::ProgramMessage;

/// At least this long between two of them, in milliseconds. A display may
/// draw more often than the host listens: it takes 100 lines a second, and
/// ends a program that goes on sending more.
const APART: f64 = 16.0;

/// What is to be done about the shape.
#[derive(Debug, PartialEq)]
pub enum Tell {
    /// The host has it.
    Nothing,
    /// It is too soon: look again with the next frame.
    Later,
    Now(ProgramMessage),
}

#[derive(Debug, Default)]
pub struct Shape {
    /// What was told, in tenths, and when.
    told: Option<([i64; 4], f64)>,
}

impl Shape {
    /// The dock is drawn with its background at `back`, at `now`.
    pub fn drawn(&mut self, back: Bounds<Pixels>, now: f64) -> Tell {
        let (at, size) = (back.origin, back.size);
        // Nothing of it is left of its window or above it.
        let tenths =
            [at.x, at.y, size.width, size.height].map(|v| (f64::from(v).max(0.0) * 10.0).round());
        let key = tenths.map(|v| v as i64);
        match self.told {
            Some((told, _)) if told == key => Tell::Nothing,
            Some((_, when)) if now - when < APART => Tell::Later,
            _ => {
                self.told = Some((key, now));
                let [x, y, width, height] = tenths.map(|v| v / 10.0);
                Tell::Now(ProgramMessage::Shape {
                    x,
                    y,
                    width,
                    height,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::rect;

    #[test]
    fn tells_of_another_shape_and_not_of_the_same() {
        let mut s = Shape::default();
        let first = s.drawn(rect(10.04, 20.0, 300.0, 60.0), 0.0);
        let message = ProgramMessage::Shape {
            x: 10.0,
            y: 20.0,
            width: 300.0,
            height: 60.0,
        };
        assert_eq!(first, Tell::Now(message));
        assert_eq!(s.drawn(rect(10.0, 20.0, 300.0, 60.0), 99.0), Tell::Nothing);
        assert!(matches!(
            s.drawn(rect(9.0, 20.0, 302.0, 60.0), 99.0),
            Tell::Now(_)
        ));
    }

    #[test]
    fn on_a_fast_display_the_host_is_not_flooded_and_hears_of_the_last() {
        let mut s = Shape::default();
        let (mut told, mut last) = (0, None);
        // Two seconds at 240 frames a second, moving all the while.
        for i in 0..480 {
            let width = 300.0 + f64::from(i);
            if let Tell::Now(m) =
                s.drawn(rect(0.0, 0.0, width, 60.0), f64::from(i) * 1000.0 / 240.0)
            {
                told += 1;
                last = Some(m);
            }
        }
        assert!((100..=130).contains(&told), "{told} in two seconds");
        // Then it is still, and drawn until that is told.
        let still = rect(0.0, 0.0, 779.0, 60.0);
        let end = (0..9)
            .map(|i| s.drawn(still, 2000.0 + f64::from(i) * 4.0))
            .find_map(|t| match t {
                Tell::Now(m) => Some(m),
                _ => None,
            });
        let end = end.or(last);
        assert!(matches!(end, Some(ProgramMessage::Shape { width, .. }) if width == 779.0));
    }
}
