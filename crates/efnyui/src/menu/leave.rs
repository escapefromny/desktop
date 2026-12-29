//! A closed menu on its way out. A chosen item's highlight goes off and on
//! again, and then the menu fades. Closed without a choice, it only fades.
use std::time::{Duration, Instant};

use super::column::Column;
use super::rows::Acts;

/// The highlight is off for the first half of this and on for the second.
/// What was chosen is done at its end, without waiting for the fade.
pub const BLINK: Duration = Duration::from_millis(100);
pub const FADE: Duration = Duration::from_millis(180);

/// A menu as it was when it closed.
#[derive(Clone, Debug)]
pub struct Closed<A: Acts> {
    pub title: usize,
    pub columns: Vec<Column<A>>,
    /// The column of the chosen item, whose `hot` row it is.
    pub chosen: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Leaving<A: Acts> {
    pub menu: Closed<A>,
    pub since: Instant,
}

/// How to draw it at some moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The chosen row is highlighted.
    pub lit: bool,
    /// Its title still is too.
    pub title: bool,
    pub opacity: f32,
}

impl<A: Acts> Leaving<A> {
    /// How long before the fade.
    pub fn wait(&self) -> Duration {
        if self.menu.chosen.is_some() { BLINK } else { Duration::ZERO }
    }

    pub fn look(&self, now: Instant) -> Look {
        let gone = now.saturating_duration_since(self.since);
        let wait = self.wait();
        if gone < wait {
            return Look { lit: gone >= wait / 2, title: true, opacity: 1.0 };
        }
        let faded = (gone - wait).as_secs_f32() / FADE.as_secs_f32();
        Look { lit: true, title: false, opacity: (1.0 - faded).clamp(0.0, 1.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::testing::Do;

    fn leaving(chosen: Option<usize>) -> Leaving<Do> {
        Leaving { menu: Closed { title: 0, columns: vec![], chosen }, since: Instant::now() }
    }

    #[test]
    fn a_choice_blinks_and_then_fades() {
        let l = leaving(Some(0));
        let at = |ms| l.look(l.since + Duration::from_millis(ms));
        assert_eq!(at(0), Look { lit: false, title: true, opacity: 1.0 });
        assert!(!at(49).lit);
        assert_eq!(at(50), Look { lit: true, title: true, opacity: 1.0 });
        assert_eq!(at(100), Look { lit: true, title: false, opacity: 1.0 });
        assert!((at(190).opacity - 0.5).abs() < 0.01);
        assert_eq!(at(5000).opacity, 0.0);
    }

    #[test]
    fn without_a_choice_it_fades_at_once() {
        let l = leaving(None);
        assert_eq!(l.look(l.since), Look { lit: true, title: false, opacity: 1.0 });
        assert!((l.look(l.since + FADE / 2).opacity - 0.5).abs() < 0.01);
        assert_eq!(l.look(l.since + FADE).opacity, 0.0);
    }
}
