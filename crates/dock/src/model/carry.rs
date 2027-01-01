//! A tile carried by the pointer: lifted out of the dock once a press on it
//! has moved, with room kept where it would go, until it is dropped there,
//! dropped off the dock (which removes it), or put back.
//!
//! The dock never decides what a tile may do: the host says so with each
//! ([`Drag`]), and hears of a drop as "this tile, before that one", which
//! stays true if the host's order changed meanwhile. The dock shows the new
//! order at once and the host's `tiles` settle it.
use super::dock::{Dock, Effect, Popup, track_for};
use super::tile::Tile;
use crate::geometry::gap::Gap;
use crate::geometry::magnify::{EDGE_MARGIN, GAP};
use crate::protocol::{Drag, ProgramMessage};

/// How far a press moves (logical px) before it carries the tile, as in an
/// open stack.
pub const LIFT_DISTANCE: f64 = crate::stack::view::input::DRAG_DISTANCE;

/// How far from the resting dock, in icons, a tile is off it.
const OFF: f64 = 1.5;

/// A left press waiting to be a click or a drag.
#[derive(Clone, Debug)]
pub(super) struct Press {
    pub key: String,
    pub at: (f64, f64),
}

#[derive(Clone, Debug)]
pub struct Carry {
    pub(super) tile: Tile,
    /// The tile that followed it, for putting it back; `None`: it was last.
    home: Option<String>,
    /// The pointer, in the window.
    at: (f64, f64),
}

/// What the UI draws at the pointer.
#[derive(Clone, Debug)]
pub struct Carried {
    pub icon: Option<crate::art::Picture>,
    pub side: f64,
    /// Its centre, in the window.
    pub at: (f64, f64),
    /// Dropped here, it leaves the dock.
    pub removes: bool,
}

/// Where a carried tile would go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    /// Before tile `i`, among the others.
    Place(usize),
    /// Where it was.
    Home,
    Remove,
}

impl Dock {
    /// The tile at the pointer goes along with it, drawn by the UI.
    pub fn carried(&self) -> Option<Carried> {
        let c = self.carry.as_ref()?;
        Some(Carried {
            icon: c.tile.icon.as_ref().map(|i| i.on(self.light)),
            side: self.icon_size(),
            at: c.at,
            removes: self.fate(c) == Fate::Remove,
        })
    }

    /// The pointer moved to `at` in the window, or beyond it with the left
    /// button held (`held`).
    pub fn pointer(&mut self, at: (f64, f64), held: bool, now: f64) -> Vec<Effect> {
        if !held {
            // The release went elsewhere.
            return self.cancel(now);
        }
        if let Some(c) = &mut self.carry {
            c.at = at;
            self.make_room(now);
            return vec![];
        }
        let Some(p) = &self.pressed else {
            return vec![];
        };
        if (at.0 - p.at.0).hypot(at.1 - p.at.1) < LIFT_DISTANCE {
            return vec![];
        }
        let i = self
            .tiles
            .iter()
            .position(|t| t.key == p.key && t.drag != Drag::None);
        match i {
            Some(i) => self.lift(i, at, now),
            // Not to be moved: still a click, if it is let go on the tile.
            None => vec![],
        }
    }

    fn lift(&mut self, i: usize, at: (f64, f64), now: f64) -> Vec<Effect> {
        self.pressed = None;
        self.asked = None;
        let tile = self.tiles.remove(i);
        self.carry = Some(Carry {
            tile,
            home: self.tiles.get(i).map(|t| t.key.clone()),
            at,
        });
        self.ramp.head(0.0, now);
        self.relay(Some(i), now);
        self.make_room(now);
        vec![Effect::Lift]
    }

    /// Lays the tiles out again after one went or came, with room open at
    /// `place`: the dock stays as long as it was.
    fn relay(&mut self, place: Option<usize>, now: f64) {
        let icon = self.icon_size();
        self.track = track_for(&self.tiles, icon);
        self.x = self.x.min(self.track.length);
        self.gap = Gap::with_width(icon + GAP);
        if let Some(place) = place {
            self.gap.open(place, self.tiles.len(), now);
        }
    }

    fn make_room(&mut self, now: f64) {
        let Some(c) = &self.carry else { return };
        let place = match self.fate(c) {
            Fate::Place(i) => Some(i),
            Fate::Home => Some(self.home(c)),
            Fate::Remove => None,
        };
        self.gap.head(place, self.tiles.len(), now);
    }

    fn home(&self, c: &Carry) -> usize {
        let at = |key: &String| self.tiles.iter().position(|t| t.key == *key);
        c.home.as_ref().and_then(at).unwrap_or(self.tiles.len())
    }

    /// Whether `at` is well clear of the resting dock.
    fn off(&self, at: (f64, f64)) -> bool {
        let half = self.gap.total() / 2.0;
        let (left, right) = (self.left() - half, self.left() + self.track.length + half);
        let bottom = self.height() - EDGE_MARGIN;
        let across = (left - at.0).max(at.0 - right);
        let above = bottom - self.thick() - at.1;
        across.max(above) > OFF * self.icon_size()
    }

    /// The places among the tiles that go in `zone`: before each, and after
    /// the last. With none, right after what leads the dock.
    fn zone(&self, zone: Drag) -> (usize, usize) {
        let first = self.tiles.iter().position(|t| t.drag == zone);
        let last = self.tiles.iter().rposition(|t| t.drag == zone);
        if let (Some(first), Some(last)) = (first, last) {
            return (first, last + 1);
        }
        let lead = self
            .tiles
            .iter()
            .take_while(|t| t.drag == Drag::None && !t.is_separator())
            .count();
        (lead, lead)
    }

    /// The place in `zone` nearest to `x`. Room opened at a place is centred
    /// where the resting tiles beside it meet, so it stays put as it opens.
    fn nearest(&self, zone: (usize, usize), x: f64) -> usize {
        let away = |i: usize| (self.left() + self.track.edge(i) - x).abs();
        (zone.0..=zone.1)
            .min_by(|&a, &b| away(a).total_cmp(&away(b)))
            .unwrap_or(zone.0)
    }

    fn fate(&self, c: &Carry) -> Fate {
        let off = self.off(c.at);
        match c.tile.drag {
            Drag::None => Fate::Home,
            Drag::Pinned | Drag::Stack | Drag::Remove if off => Fate::Remove,
            Drag::Remove => Fate::Home,
            Drag::Pinned | Drag::Stack => {
                // The only one of its kind has nowhere else to go.
                if !self.tiles.iter().any(|t| t.drag == c.tile.drag) {
                    return Fate::Home;
                }
                Fate::Place(self.nearest(self.zone(c.tile.drag), c.at.0))
            }
            Drag::Pin => {
                let zone = self.zone(Drag::Pinned);
                let end = self.left() + self.track.edge(zone.1);
                if off || c.at.0 > end + (self.icon_size() + GAP) / 2.0 {
                    return Fate::Home;
                }
                Fate::Place(self.nearest(zone, c.at.0))
            }
        }
    }

    /// The left button came up at `at`: a carried tile is dropped, a press
    /// that stayed on its tile is a click.
    pub fn release(&mut self, at: (f64, f64), now: f64) -> Vec<Effect> {
        if let Some(c) = &mut self.carry {
            c.at = at;
            return self.put_down(now);
        }
        let Some(p) = self.pressed.take() else {
            return vec![];
        };
        match self.tile(at.0) {
            Some(i) if self.tiles[i].key == p.key && self.over(i, at.1) => self.activate(i),
            _ => vec![],
        }
    }

    fn put_down(&mut self, now: f64) -> Vec<Effect> {
        let Some(c) = self.carry.take() else {
            return vec![];
        };
        let key = c.tile.key.clone();
        let home = self.home(&c);
        let place = match self.fate(&c) {
            Fate::Remove => {
                // The host's tiles bring it back if it is still running.
                return vec![Effect::Land, Effect::Say(ProgramMessage::Remove { key })];
            }
            Fate::Home => home,
            Fate::Place(i) => i,
        };
        // What an app pinned here joins, or what it already is among.
        let zone = match c.tile.drag {
            Drag::Pin => Drag::Pinned,
            other => other,
        };
        let before = self.tiles.get(place).filter(|t| t.drag == zone);
        let before = before.map(|t| t.key.clone());
        self.tiles.insert(place, c.tile);
        self.relay(None, now);
        let mut effects = vec![Effect::Land];
        if place != home {
            effects.push(Effect::Say(ProgramMessage::Arrange { key, before }));
        }
        effects
    }

    /// Puts a carried tile back, and forgets a press.
    pub fn cancel(&mut self, now: f64) -> Vec<Effect> {
        self.pressed = None;
        let Some(c) = self.carry.take() else {
            return vec![];
        };
        let home = self.home(&c);
        self.tiles.insert(home, c.tile);
        self.relay(None, now);
        vec![Effect::Land]
    }

    /// The host's new `tiles` while one of them is carried: it stays out of
    /// them, or, no longer there, is let go.
    pub(super) fn keep_carrying(&mut self, now: f64) -> Vec<Effect> {
        let Some(c) = &mut self.carry else {
            return vec![];
        };
        let Some(i) = self.tiles.iter().position(|t| t.key == c.tile.key) else {
            self.carry = None;
            self.relay(None, now);
            return vec![Effect::Land];
        };
        c.tile = self.tiles.remove(i);
        c.home = self.tiles.get(i).map(|t| t.key.clone());
        let was = self.gap.place().map(|p| p.min(self.tiles.len()));
        self.relay(was, now);
        self.make_room(now);
        vec![]
    }

    /// A left press at `at`, with `popup` open: what is open closes, and the
    /// tile waits to be let go or moved.
    pub fn press(&mut self, at: (f64, f64), popup: Popup) -> Vec<Effect> {
        let mut effects = vec![];
        self.pressed = None;
        if self.closes(popup, &mut effects) {
            return effects;
        }
        self.pressed = self.tile(at.0).map(|i| Press {
            key: self.tiles[i].key.clone(),
            at,
        });
        effects
    }
}
