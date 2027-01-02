//! The dock: what the host said last, the pointer, the bounces and the
//! room for a drag, and what a message or a press does to them.
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use gpui::{Bounds, Pixels};

use super::carry::{Carry, Press};
use super::menu;
use super::screen::sane;
use super::tile::{Kind, Tile};
pub use super::types::{Effect, Popup, StackRequest};
use crate::art::page::Page;
use crate::exit;
use crate::geometry::gap::Gap;
use crate::geometry::magnify::{self, EDGE_MARGIN, ICON, PADDING, SEPARATOR, Track};
use crate::geometry::motion::Ramp;
use crate::link::Event;
use crate::log;
use crate::protocol::{AppState, Config, HostMessage, ProgramMessage, Screen};

/// Room above the tallest icon for its label and the bounce.
const HEADROOM: f64 = 40.0;

/// Pages kept for keys no tile has (yet): a page may come before the tiles
/// that name it, but a host that sends pages for ever-new keys must not
/// grow the dock. More stacks than a dock has, as the page thread keeps.
pub(super) const UNNAMED_PAGES: usize = 64;

/// The most memory ([`Page::bytes`]) the pages for keys no tile has hold
/// besides the latest, which is always kept: room for two 1000-item grids
/// at scale 2 sent just before their tiles, where 64 of them would hold
/// 2 GB.
pub(super) const UNNAMED_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct Dock {
    pub config: Option<Config>,
    pub screen: Option<Screen>,
    pub tiles: Vec<Tile>,
    /// The dock is light, and symbolic icons on it dark.
    pub light: bool,
    tiles_seen: bool,
    shown: bool,
    pub track: Track,
    pub ramp: Ramp,
    /// The pointer along the resting track.
    pub x: f64,
    /// Bouncing apps: when each started, and when it was told to stop.
    pub bounces: HashMap<String, (f64, Option<f64>)>,
    pub(super) states: HashMap<String, AppState>,
    pub gap: Gap,
    pub(super) pages: HashMap<String, Arc<Page>>,
    /// The keys in `pages` that no tile has, oldest first, with what each
    /// page holds.
    unnamed: VecDeque<(String, usize)>,
    /// A right click waiting for its menu, and the icon it goes above.
    pub(super) asked: Option<(String, Bounds<Pixels>)>,
    pub(super) pressed: Option<Press>,
    /// The tile the pointer carries: not in `tiles` meanwhile.
    pub(super) carry: Option<Carry>,
}

pub fn track_for(tiles: &[Tile], icon: f64) -> Track {
    let extent = |t: &Tile| {
        if t.is_separator() {
            SEPARATOR
        } else {
            icon + magnify::GAP
        }
    };
    Track::new_with_icon(&tiles.iter().map(extent).collect::<Vec<_>>(), icon)
}

impl Dock {
    /// The resting icon size (default before any config).
    pub fn icon_size(&self) -> f64 {
        self.config.map_or(ICON, |c| f64::from(c.icon_size))
    }

    /// The background's thickness across the dock.
    pub fn thick(&self) -> f64 {
        magnify::thick(self.icon_size())
    }

    /// Of the dock's background and of a grid's, in percent (0 before any
    /// config).
    pub fn opacities(&self) -> (u32, u32) {
        self.config.map_or((0, 0), |c| (c.opacity, c.grid_opacity))
    }

    /// The setting's largest icon scale (1 before any config).
    pub fn max_scale(&self) -> f64 {
        magnify::max_scale_for(self.config.map_or(0, |c| c.magnification), self.icon_size())
    }

    /// The size icons grow to: the rest size when magnification is off.
    pub fn magnified(&self) -> f64 {
        self.icon_size() * self.max_scale()
    }

    pub fn width(&self) -> f64 {
        self.screen.map_or(1.0, |s| s.width)
    }

    pub fn height(&self) -> f64 {
        HEADROOM + self.magnified() + PADDING * 2.0 + EDGE_MARGIN
    }

    /// The resting dock's left end in the window: it is centred.
    pub fn left(&self) -> f64 {
        ((self.width() - self.track.length) / 2.0).round()
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    fn animate(&self) -> bool {
        self.config.is_some_and(|c| c.animate_opening)
    }

    fn bounce(&mut self, key: &str, now: f64) {
        self.bounces.entry(key.to_string()).or_insert((now, None));
    }

    fn land(&mut self, key: &str, now: f64) {
        if let Some(b) = self.bounces.get_mut(key) {
            b.1.get_or_insert(now);
        }
    }

    fn ready(&mut self, effects: &mut Vec<Effect>) {
        if !self.shown && self.config.is_some() && self.screen.is_some() && self.tiles_seen {
            self.shown = true;
            effects.push(Effect::Show);
        }
    }

    fn set_tiles(&mut self, tiles: Vec<Tile>, now: f64) -> Vec<Effect> {
        for t in &tiles {
            let Kind::App { state, .. } = t.kind else {
                continue;
            };
            let was = self.states.insert(t.key.clone(), state);
            match state {
                AppState::Starting if self.animate() => self.bounce(&t.key, now),
                // It is up, or it stopped: land at the end of this hop.
                AppState::Running => self.land(&t.key, now),
                AppState::Stopped if was.is_some_and(|w| w != AppState::Stopped) => {
                    self.land(&t.key, now)
                }
                _ => {}
            }
        }
        self.states.retain(|k, _| tiles.iter().any(|t| t.key == *k));
        // What was dropped fills the room made for it.
        let same = tiles.len() == self.tiles.len()
            && tiles.iter().zip(&self.tiles).all(|(a, b)| a.key == b.key);
        if !same && self.carry.is_none() {
            self.gap = Gap::with_width(self.icon_size() + magnify::GAP);
        }
        self.track = track_for(&tiles, self.icon_size());
        self.x = self.x.min(self.track.length);
        self.pages
            .retain(|key, _| tiles.iter().any(|t| t.key == *key));
        self.unnamed.clear();
        self.tiles = tiles;
        self.tiles_seen = true;
        self.keep_carrying(now)
    }

    /// Keeps `page` for its stack. Of those for keys no tile has: the
    /// latest, and before it as many as fit in [`UNNAMED_PAGES`] and
    /// [`UNNAMED_BYTES`].
    fn keep_page(&mut self, page: Arc<Page>) {
        let key = page.key.clone();
        let bytes = page.bytes();
        self.pages.insert(key.clone(), page);
        if self.tiles.iter().any(|t| t.key == key) {
            return;
        }
        self.unnamed.retain(|(k, _)| *k != key);
        self.unnamed.push_back((key, bytes));
        let older =
            |u: &VecDeque<(String, usize)>| u.iter().rev().skip(1).map(|(_, b)| b).sum::<usize>();
        while self.unnamed.len() > UNNAMED_PAGES || older(&self.unnamed) > UNNAMED_BYTES {
            if let Some((old, _)) = self.unnamed.pop_front() {
                self.pages.remove(&old);
            }
        }
    }

    /// What `event` does.
    pub fn hear(&mut self, event: Event, now: f64) -> Vec<Effect> {
        let mut effects = vec![];
        match event {
            Event::Tiles(tiles) => effects.extend(self.set_tiles(tiles, now)),
            Event::Stack(page) => self.keep_page(page),
            Event::Subfolder(page) => effects.push(Effect::Subfolder(page)),
            Event::End => effects.push(Effect::Quit(exit::OK)),
            Event::Failed => effects.push(Effect::Quit(exit::FAILURE)),
            Event::Host(message) => self.host(message, now, &mut effects),
        }
        self.ready(&mut effects);
        effects
    }

    fn host(&mut self, message: HostMessage, now: f64, effects: &mut Vec<Effect>) {
        match message {
            HostMessage::Config(c) => {
                let (old_icon, height) = (self.icon_size(), self.height());
                if !c.animate_opening {
                    self.bounces.clear();
                }
                self.config = Some(c);
                let icon = self.icon_size();
                if icon != old_icon {
                    self.track = track_for(&self.tiles, icon);
                    self.x = self.x.min(self.track.length);
                    self.gap.set_width(icon + magnify::GAP);
                }
                if self.shown && self.height() != height {
                    effects.push(Effect::Resize);
                }
            }
            HostMessage::Screen(s) => {
                let s = sane(s);
                // An open view was laid out for the old one.
                if self.screen.is_some_and(|old| old != s) {
                    self.asked = None;
                    effects.push(Effect::Dismiss);
                    effects.extend(self.cancel(now));
                }
                if self.shown && self.screen.is_none_or(|old| old.width != s.width) {
                    effects.push(Effect::Resize);
                }
                self.screen = Some(s);
            }
            HostMessage::Menu { key, entries } => match self.asked.take() {
                Some((asked, anchor)) if asked == key => {
                    effects.push(Effect::OpenMenu {
                        key,
                        entries: menu::kept(entries),
                        anchor,
                    });
                }
                other => {
                    self.asked = other;
                    log::once("menu", "ignored a menu nobody is waiting for (logged once)");
                }
            },
            // The shell's drag and the dock's own never run together.
            HostMessage::Gap(_) if self.carry.is_some() => {}
            HostMessage::Gap(place) => {
                let place = place.map(|p| p as usize);
                self.gap.head(place, self.tiles.len(), now);
            }
            HostMessage::Close => {
                self.asked = None;
                effects.push(Effect::Dismiss);
                effects.extend(self.cancel(now));
            }
            HostMessage::Launched { key } => {
                if self.animate() && self.tiles.iter().any(|t| t.key == key) {
                    self.bounce(&key, now);
                }
            }
            HostMessage::Ping { id } => effects.push(Effect::Say(ProgramMessage::Pong { id })),
            // The reader turns these into events of their own, and keeps a
            // second hello from coming this far.
            HostMessage::Hello { .. }
            | HostMessage::Tiles(_)
            | HostMessage::Stack { .. }
            | HostMessage::Subfolder(_) => {}
        }
    }
}
