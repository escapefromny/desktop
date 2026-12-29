//! What the pointer does on the dock: hover, presses, right clicks and
//! dropped files.
use super::dock::{Dock, Effect, Popup, StackRequest, track_for};
use super::tile::Kind;
use crate::geometry::magnify::{EDGE_MARGIN, PADDING};
use crate::geometry::rect;
use crate::log;
use crate::protocol::ProgramMessage;

impl Dock {
    pub fn follow(&mut self, x: f64, now: f64) {
        if self.carry.is_some() {
            return;
        }
        self.x = (x - self.left()).clamp(0.0, self.track.length);
        self.ramp.head(1.0, now);
    }

    pub fn leave(&mut self, now: f64) {
        self.ramp.head(0.0, now);
    }

    /// The tile at `x` in the window, but a separator.
    pub fn tile(&self, x: f64) -> Option<usize> {
        let i = self.track.tile_at(x - self.left())?;
        (!self.tiles.get(i)?.is_separator()).then_some(i)
    }

    /// Whether a press only closes what is open; closes it.
    pub(super) fn closes(&mut self, popup: Popup, effects: &mut Vec<Effect>) -> bool {
        match popup {
            Popup::None => false,
            Popup::View { closing: false } => {
                self.asked = None;
                effects.push(Effect::CloseView);
                true
            }
            // A menu, or a view on its way out: make room for what comes
            // next. A press on the dock with a menu open only closes it.
            Popup::Menu | Popup::View { closing: true } => {
                self.asked = None;
                effects.push(Effect::Dismiss);
                popup == Popup::Menu
            }
        }
    }

    /// Whether `y` is on tile `i` as tall as it has grown, its margins
    /// included.
    pub(super) fn over(&self, i: usize, y: f64) -> bool {
        let scale = self.track.tiles.get(i).map_or(1.0, |t| t.1);
        let top = self.height() - EDGE_MARGIN - PADDING - self.icon_size() * scale - PADDING;
        y >= top && y <= self.height()
    }

    /// Tile `i` was clicked.
    pub(super) fn activate(&mut self, i: usize) -> Vec<Effect> {
        let mut effects = vec![];
        let key = self.tiles[i].key.clone();
        if self.tiles[i].kind == Kind::Stack {
            match self.stack(i) {
                Some(request) => {
                    self.asked = None;
                    effects.push(Effect::OpenStack(request));
                }
                None => log::line(format_args!(
                    "{} is not ready yet: no page for it has come",
                    log::shown(&key)
                )),
            }
        } else {
            effects.push(Effect::Say(ProgramMessage::Click { key }));
        }
        effects
    }

    /// Where stack tile `i` opens its view.
    fn stack(&self, i: usize) -> Option<StackRequest> {
        let page = self.pages.get(&self.tiles.get(i)?.key)?.clone();
        let screen = self.screen?;
        let icon_size = self.icon_size();
        let mut rest = track_for(&self.tiles, icon_size);
        rest.compute(0.0, 0.0, 1.0);
        // It opens as far above the tile as the tile has grown.
        let grown = icon_size * (self.track.tiles.get(i)?.1 - 1.0).max(0.0);
        let tile = (
            self.left() + rest.tiles.get(i)?.0,
            screen.height - EDGE_MARGIN - PADDING - icon_size / 2.0 - grown,
        );
        let tall = EDGE_MARGIN + self.thick() + self.magnified() - icon_size;
        let strip = [self.left(), screen.height - tall, self.track.length, tall];
        Some(StackRequest {
            page,
            screen,
            tile,
            strip,
        })
    }

    /// A right press at `x`: asks the host for the tile's menu.
    pub fn right_press(&mut self, x: f64, popup: Popup) -> Vec<Effect> {
        let mut effects = vec![];
        if self.carry.is_some() || self.closes(popup, &mut effects) {
            return effects;
        }
        self.pressed = None;
        let Some(i) = self.tile(x) else {
            return effects;
        };
        // Where the icon ends up, even if it is still growing.
        let icon_size = self.icon_size();
        let mut full = track_for(&self.tiles, icon_size);
        full.compute(self.x, 1.0, self.max_scale());
        let Some(&(c, s)) = full.tiles.get(i) else {
            return effects;
        };
        let side = icon_size * s;
        let top = self.height() - EDGE_MARGIN - PADDING - side;
        let anchor = rect(self.left() + c - side / 2.0, top, side, side);
        let key = self.tiles[i].key.clone();
        effects.push(Effect::Say(ProgramMessage::AskMenu { key: key.clone() }));
        self.asked = Some((key, anchor));
        effects
    }

    /// Files dropped at `x`, for a tile that takes them.
    pub fn drop_files(&mut self, x: f64, files: Vec<String>) -> Vec<Effect> {
        let Some(i) = self.tile(x) else { return vec![] };
        let tile = &self.tiles[i];
        match tile.kind {
            Kind::App { files: true, .. } if !files.is_empty() => {
                let key = tile.key.clone();
                vec![Effect::Say(ProgramMessage::DropFiles { key, files })]
            }
            _ => vec![],
        }
    }
}
