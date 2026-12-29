//! The volume slider: a speaker to mute with, a track to drag along, and the
//! number. Places are from its own top left corner.
use efnyui::geometry::{rect, Rect, Spot};
use crate::sound::Wish;

pub const SIZE: (f32, f32) = (270.0, 42.0);
/// The speaker, which mutes and unmutes.
pub const SPEAKER: Rect = rect(4.0, 7.0, 28.0, 28.0);
/// The middle of the knob goes from one end of this to the other.
pub const TRACK: Rect = rect(46.0, 18.0, 162.0, 6.0);
pub const KNOB: f32 = 18.0;
/// A press this far above or below the track still takes hold of it.
const REACH: f32 = 12.0;
/// One notch of a wheel is a menu row high, and goes this far.
const NOTCH: f32 = 0.05;

/// `level` moved by scrolling `dy`: down is quieter.
pub fn scrolled(level: f32, dy: f32) -> f32 {
    (level - dy / efnyui::menu::column::ROW * NOTCH).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    /// 0 to 1.
    pub level: f32,
    pub muted: bool,
}

impl Slider {
    fn set(&mut self, level: f32) -> Option<Wish> {
        if level == self.level && !self.muted {
            return None;
        }
        // Whoever turns it up wants to hear it.
        *self = Slider { level, muted: false };
        Some(Wish::Level(level))
    }

    /// Takes hold of the knob, or brings it to `p`; None if `p` is not on it.
    pub fn press(&mut self, p: Spot) -> Option<Wish> {
        let hold = rect(TRACK.x - KNOB / 2.0, TRACK.y - REACH, TRACK.w + KNOB, TRACK.h + 2.0 * REACH);
        hold.contains(p).then(|| self.drag(p).unwrap_or(Wish::Level(self.level)))
    }

    /// Follows `p`, wherever that is. None if that changes nothing.
    pub fn drag(&mut self, p: Spot) -> Option<Wish> {
        self.set(((p.x - TRACK.x) / TRACK.w).clamp(0.0, 1.0))
    }

    pub fn click(&mut self, p: Spot) -> Option<Wish> {
        SPEAKER.contains(p).then(|| {
            self.muted = !self.muted;
            Wish::Mute(self.muted)
        })
    }

    pub fn roll(&mut self, dy: f32) -> Option<Wish> {
        self.set(scrolled(self.level, dy))
    }

    /// How much of the track is filled, and the number beside it.
    pub fn shown(&self) -> (f32, String) {
        let level = if self.muted { 0.0 } else { self.level };
        (level, if self.muted { "Mute".into() } else { format!("{:.0}%", level * 100.0) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use efnyui::geometry::spot;

    fn at(level: f32) -> Spot {
        spot(TRACK.x + TRACK.w * level, TRACK.y + 2.0)
    }

    #[test]
    fn goes_where_it_is_dragged_and_no_further() {
        let mut s = Slider { level: 0.2, muted: false };
        assert_eq!(s.press(at(0.5)), Some(Wish::Level(0.5)));
        assert_eq!(s.drag(spot(9000.0, -50.0)), Some(Wish::Level(1.0)));
        assert_eq!(s.drag(spot(9500.0, 0.0)), None, "it is there already");
        assert_eq!(s.drag(spot(-9000.0, 0.0)), Some(Wish::Level(0.0)));
        assert_eq!(s.press(spot(5.0, 20.0)), None, "the speaker is not the track");
        assert_eq!(s.press(at(0.0)), Some(Wish::Level(0.0)), "a press takes hold even where the knob is");
    }

    #[test]
    fn the_speaker_mutes_and_moving_the_knob_unmutes() {
        let mut s = Slider { level: 0.5, muted: false };
        let speaker = spot(SPEAKER.x + 5.0, SPEAKER.y + 5.0);
        assert_eq!((s.click(speaker), s.shown()), (Some(Wish::Mute(true)), (0.0, "Mute".into())));
        assert_eq!((s.click(speaker), s.shown()), (Some(Wish::Mute(false)), (0.5, "50%".into())));
        assert_eq!(s.click(at(0.9)), None);
        s.muted = true;
        assert_eq!((s.drag(at(0.5)), s.muted), (Some(Wish::Level(0.5)), false));
    }

    #[test]
    fn a_notch_down_is_quieter() {
        let mut s = Slider { level: 0.5, muted: false };
        s.roll(efnyui::menu::column::ROW);
        assert!((s.level - 0.45).abs() < 1e-6);
        assert_eq!(scrolled(0.02, 1000.0), 0.0);
        assert_eq!(scrolled(0.98, -1000.0), 1.0);
    }
}
