//! Menu tracking: what presses, moves, releases and keys do to titles and
//! their open menu, as on macOS. Titles are what menus belong to: the words
//! on a menu bar, or an icon on the dock. Hovering switches menus once one is open, a
//! press can be dragged to an item and let go there, and flyouts open on
//! hover. Pure: the caller draws, asks snake for rows and runs what is chosen.
use std::time::{Duration, Instant};

use super::column::{Column, Metrics, Place};
use super::head::{Did, Head};
use super::leave::Closed;
use super::rows::{Acts, Row, Source};
use crate::geometry::{heads_for, spot, Rect, Spot};

mod key;
mod point;
mod press;
mod typing;

/// How long the pointer may cross other rows on its way to a flyout.
pub const HOLD: Duration = Duration::from_millis(300);
/// Outside everything.
const NOWHERE: Spot = spot(-1.0, -1.0);
/// How often a menu moves under a pointer resting on its arrow, and how far.
pub const CREEP: Duration = Duration::from_millis(16);
const CREEP_BY: f32 = 6.0;
/// Typed letters this close together make one word.
pub const WORD: Duration = Duration::from_millis(1000);

#[derive(Clone, Debug)]
pub struct Title<A: Acts> {
    pub label: String,
    pub art: A::Art,
    pub rect: Rect,
    pub source: Source<A>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect<A> {
    Nothing,
    Redraw,
    /// Get these rows, and give them to `fill` with this ticket.
    Fetch { ticket: u64, id: String },
    /// Call `settle` after `HOLD`: the pointer may have stopped short of the flyout.
    Hold,
    /// The menu is closed; do this.
    Do(A),
    /// Do this, and leave the menu open.
    Say(A),
    Close,
}

impl<A> From<Did<A>> for Effect<A> {
    fn from(did: Did<A>) -> Effect<A> {
        match did {
            Did::Nothing => Effect::Nothing,
            Did::Changed => Effect::Redraw,
            Did::Said(act) => Effect::Say(act),
        }
    }
}

#[derive(Debug)]
struct Open<A: Acts> {
    title: usize,
    columns: Vec<Column<A>>,
    /// The columns are still the last title's: this one's rows are on their way.
    stale: bool,
    /// The row of the last column whose flyout is on its way.
    awaited: Option<usize>,
    /// Highlight the first row once there are rows: the keyboard came here.
    keyed: bool,
    pointer: Spot,
    hold: Option<Instant>,
    /// The press that opened it is still down.
    pressed: bool,
    /// The column whose head has something held in it, like a slider's knob.
    held: Option<usize>,
    word: Option<(String, Instant)>,
}

#[derive(Debug)]
pub struct Track<A: Acts> {
    pub titles: Vec<Title<A>>,
    /// Menus go up from the bottom of the room, not down from its top.
    pub above: bool,
    metrics: Metrics,
    open: Option<Open<A>>,
    /// The menu the last Do or Close closed, to see out.
    closed: Option<Closed<A>>,
    ticket: u64,
    /// The submenu the last ticket is for.
    asked: String,
}

impl<A: Acts> Track<A> {
    pub fn new(metrics: Metrics) -> Self {
        Track { titles: vec![], above: false, metrics, open: None, closed: None, ticket: 0, asked: String::new() }
    }

    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    /// New text widths, for a new font. An open menu keeps its size.
    pub fn set_rulers(&mut self, label: Box<dyn Fn(&str) -> f32>, keys: Box<dyn Fn(&str) -> f32>) {
        (self.metrics.label, self.metrics.keys) = (label, keys);
    }

    pub fn set_room(&mut self, room: Rect) {
        self.metrics.room = room;
    }

    /// The title whose menu is open.
    pub fn title(&self) -> Option<usize> {
        self.open.as_ref().map(|o| o.title)
    }

    pub fn columns(&self) -> &[Column<A>] {
        self.open.as_ref().map_or(&[], |o| &o.columns)
    }

    /// The menu just closed, once.
    pub fn take_closed(&mut self) -> Option<Closed<A>> {
        self.closed.take()
    }

    /// Closes it with nothing to see out.
    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn title_at(&self, p: Spot) -> Option<usize> {
        self.titles.iter().position(|t| t.rect.contains(p))
    }

    /// Opens the menu of `title` with nothing pressed.
    pub fn show(&mut self, title: usize) -> Effect<A> {
        self.go(title, false, false, NOWHERE)
    }

    /// Where the menu of `title` goes.
    fn place(&self, title: usize) -> Place {
        let r = self.titles[title].rect;
        if self.above { Place::Above(r) } else { Place::Under(r.x) }
    }

    fn go(&mut self, title: usize, keyed: bool, pressed: bool, pointer: Spot) -> Effect<A> {
        // The menu shown stays until the next one is there, so nothing flashes.
        let columns = self.open.take().map(|o| o.columns).unwrap_or_default();
        self.open = Some(Open {
            title, columns, stale: true, awaited: None, keyed, pointer, hold: None, pressed, held: None, word: None,
        });
        self.ticket += 1;
        match self.titles[title].source.clone() {
            Source::Rows(rows) => {
                self.put(None, rows);
                Effect::Redraw
            }
            Source::Headed(head, rows) => {
                self.put(Some(head), rows);
                Effect::Redraw
            }
            Source::Ask(id) => self.fetch(id),
        }
    }

    fn fetch(&mut self, id: String) -> Effect<A> {
        self.asked.clone_from(&id);
        Effect::Fetch { ticket: self.ticket, id }
    }

    /// The submenu last asked for, which offers the rows that come.
    pub fn asked(&self) -> &str {
        &self.asked
    }

    /// The rows asked for with `ticket`; false if nobody waits for them now.
    pub fn fill(&mut self, ticket: u64, rows: Vec<Row<A>>) -> bool {
        let wanted = ticket == self.ticket && self.open.as_ref().is_some_and(|o| o.stale || o.awaited.is_some());
        if wanted {
            self.put(None, rows);
        }
        wanted
    }

    /// Rows for the title just opened, or for the flyout awaited.
    fn put(&mut self, head: Option<A::Head>, mut rows: Vec<Row<A>>) {
        let Some(place) = self.title().map(|t| self.place(t)) else { return };
        let Some(o) = &mut self.open else { return };
        if rows.is_empty() && head.is_none() {
            rows.push(Row::note("No Items"));
        }
        let mut column = if o.stale {
            o.stale = false;
            o.columns.clear();
            Column::headed(head, rows, place, None, &self.metrics)
        } else {
            let (Some(i), Some(menu)) = (o.awaited.take(), o.columns.last()) else { return };
            Column::headed(head, rows, Place::Beside { menu: menu.rect, row: menu.row(i) }, Some(i), &self.metrics)
        };
        if std::mem::take(&mut o.keyed) {
            column.hot = column.step(true);
        }
        o.columns.push(column);
    }

    /// Opens the flyout of row `i` in the last column.
    fn fly(&mut self, i: usize, keyed: bool) -> Effect<A> {
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let Some(Row::Submenu { source, .. }) = o.columns.last().map(|c| &c.rows[i]) else { return Effect::Redraw };
        let source = source.clone();
        o.awaited = Some(i);
        o.keyed = keyed;
        self.ticket += 1;
        match source {
            Source::Rows(rows) => {
                self.put(None, rows);
                Effect::Redraw
            }
            Source::Headed(head, rows) => {
                self.put(Some(head), rows);
                Effect::Redraw
            }
            Source::Ask(id) => self.fetch(id),
        }
    }

    /// Whether something is held, like a slider's knob.
    pub fn holds(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.held.is_some())
    }

    /// The source of the open title changed: shows that, in place.
    pub fn renew(&mut self) {
        // Nor under a password that is being typed.
        if self.field().is_some() {
            return;
        }
        let Some(o) = self.open.as_mut().filter(|o| !o.stale && o.held.is_none()) else { return };
        let (head, rows) = match &self.titles[o.title].source {
            Source::Rows(rows) => (None, rows),
            Source::Headed(head, rows) => (Some(head), rows),
            Source::Ask(_) => return,
        };
        let Some(c) = o.columns.first_mut() else { return };
        if let (Some(old), Some(new)) = (&mut c.head, head) {
            old.renew(new);
        }
        if c.rows != *rows {
            let rows = rows.clone();
            self.reshape(rows);
        }
    }

    pub fn moved(&mut self, p: Spot, now: Instant) -> Effect<A> {
        let title = self.title_at(p);
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let from = std::mem::replace(&mut o.pointer, p);
        if let Some(c) = o.held {
            return o.columns[c].head_from(p).map_or(Effect::Nothing, |(head, p)| head.drag(p).into());
        }
        if let Some(i) = title {
            if i == o.title {
                return Effect::Nothing;
            }
            let pressed = o.pressed;
            return self.go(i, false, pressed, p);
        }
        if o.stale {
            return Effect::Nothing;
        }
        // Crossing other rows on the way to an open flyout.
        let crossing = o.columns.iter().rposition(|c| c.rect.contains(p)).is_some_and(|c| {
            o.columns.get(c + 1).is_some_and(|next| next.parent != o.columns[c].row_at(p) && heads_for(from, p, next.rect))
        });
        if crossing && o.hold.is_none_or(|since| now.duration_since(since) < HOLD) {
            let first = o.hold.is_none();
            o.hold.get_or_insert(now);
            return if first { Effect::Hold } else { Effect::Nothing };
        }
        o.hold = None;
        self.point(p)
    }

    /// The pointer left the bar and its menus.
    pub fn left(&mut self, now: Instant) -> Effect<A> {
        // What is held follows it back in from wherever it was last.
        if self.holds() {
            return Effect::Nothing;
        }
        self.moved(NOWHERE, now)
    }

    /// After `Hold`: whatever the pointer rests on now counts.
    pub fn settle(&mut self) -> Effect<A> {
        let Some(o) = &mut self.open else { return Effect::Nothing };
        if o.hold.take().is_none() || o.stale {
            return Effect::Nothing;
        }
        let p = o.pointer;
        self.point(p)
    }

    /// Whether the pointer rests on an arrow, so `creep` has something to do.
    pub fn creeps(&self) -> bool {
        self.open.as_ref().filter(|o| !o.stale).is_some_and(|o| o.columns.last().is_some_and(|c| c.arrow_at(o.pointer) != 0.0))
    }

    /// Scrolls a little towards the arrow the pointer rests on.
    pub fn creep(&mut self) -> Effect<A> {
        if !self.creeps() {
            return Effect::Nothing;
        }
        if let Some((c, p)) = self.open.as_mut().and_then(|o| Some((o.columns.last_mut()?, o.pointer))) {
            c.scroll_by(c.arrow_at(p) * CREEP_BY);
        }
        Effect::Redraw
    }

    pub fn wheel(&mut self, p: Spot, dy: f32) -> Effect<A> {
        let Some(o) = self.open.as_mut().filter(|o| !o.stale) else { return Effect::Nothing };
        // Only the innermost menu scrolls; a flyout would part from its row.
        let Some(c) = o.columns.last_mut().filter(|c| c.rect.contains(p)) else { return Effect::Nothing };
        if let Some((head, _)) = c.head_at(p) {
            return head.roll(dy).into();
        }
        c.scroll_by(dy);
        self.point(p);
        Effect::Redraw
    }
}

fn leads_on<A: Acts>(column: &Column<A>, row: Option<usize>) -> bool {
    row.is_some_and(|i| matches!(column.rows[i], Row::Submenu { .. }))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod typing_tests;
