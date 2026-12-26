//! What a menu can have above its rows. Places are from its own top left.
use crate::calendar::{self, Month};
use crate::geometry::Spot;
use crate::rows::Act;
use crate::slider::{self, Slider};
use crate::sound::Wish;

#[derive(Clone, Debug, PartialEq)]
pub enum Head {
    Calendar(Month),
    Volume(Slider),
}

/// What came of something done to it.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Nothing,
    /// It looks different now.
    Changed,
    /// That, and this is to be done. The menu stays open.
    Said(Act),
}

impl From<bool> for Did {
    fn from(changed: bool) -> Did {
        if changed { Did::Changed } else { Did::Nothing }
    }
}

impl From<Option<Wish>> for Did {
    fn from(wish: Option<Wish>) -> Did {
        wish.map_or(Did::Nothing, |w| Did::Said(Act::Sound(w)))
    }
}

impl Head {
    pub fn size(&self) -> (f32, f32) {
        match self {
            Head::Calendar(_) => calendar::SIZE,
            Head::Volume(_) => slider::SIZE,
        }
    }

    /// Pressed at `p`: what that does if it takes hold of something, which
    /// `drag` then moves until the button is let go.
    pub fn press(&mut self, p: Spot) -> Option<Did> {
        match self {
            Head::Calendar(_) => None,
            Head::Volume(slider) => slider.press(p).map(|w| Did::Said(Act::Sound(w))),
        }
    }

    pub fn drag(&mut self, p: Spot) -> Did {
        match self {
            Head::Calendar(_) => Did::Nothing,
            Head::Volume(slider) => slider.drag(p).into(),
        }
    }

    pub fn click(&mut self, p: Spot) -> Did {
        match self {
            Head::Calendar(month) => month.click(p).into(),
            Head::Volume(slider) => slider.click(p).into(),
        }
    }

    pub fn roll(&mut self, dy: f32) -> Did {
        match self {
            Head::Calendar(month) => month.roll(dy).into(),
            Head::Volume(slider) => slider.roll(dy).into(),
        }
    }

    pub fn key(&mut self, key: &str) -> bool {
        match (self, key) {
            (Head::Calendar(month), "pageup") => month.go(-1),
            (Head::Calendar(month), "pagedown") => month.go(1),
            _ => return false,
        }
        true
    }

    /// Takes over what changed outside, while its menu is open.
    pub fn renew(&mut self, new: &Head) {
        if let (Head::Volume(slider), Head::Volume(new)) = (self, new) {
            *slider = *new;
        }
        // The calendar stays on the page it was turned to.
    }
}
