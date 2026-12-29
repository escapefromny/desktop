//! A password's field in a menu, and rows that change while it is open.
use std::time::Instant;

use super::{Effect, Track};
use crate::geometry::Spot;
use crate::menu::column::Column;
use crate::menu::field::{Field, Hit};
use crate::menu::rows::{Acts, Row};

fn field_in<A: Acts>(rows: &[Row<A>]) -> Option<usize> {
    rows.iter().position(|r| matches!(r, Row::Field(_)))
}

impl<A: Acts> Track<A> {
    /// The field, if the open menu has one. Only a title's own menu can.
    pub fn field(&mut self) -> Option<&mut Field<A>> {
        self.open.as_mut()?.columns.first_mut()?.rows.iter_mut().find_map(|r| if let Row::Field(f) = r { Some(f) } else { None })
    }

    /// Gives the open title's menu other rows, in place.
    pub(super) fn reshape(&mut self, rows: Vec<Row<A>>) {
        let Some(place) = self.title().map(|t| self.place(t)) else { return };
        let Some(o) = &mut self.open else { return };
        let Some(old) = o.columns.first_mut() else { return };
        let mut new = Column::headed(old.head.take(), rows, place, None, &self.metrics);
        // Never narrower, or it would twitch as names come and go.
        new.widen(old.rect.w, &self.metrics);
        new.scroll_by(old.scroll);
        // What was lit stays lit: by where the pointer is if that lit it,
        // else by its name.
        let lit = old.hot.map(|i| (old.row_at(o.pointer) == Some(i), old.rows[i].label().to_string()));
        new.hot = lit.and_then(|(pointed, name)| {
            if pointed { new.row_at(o.pointer) } else { new.rows.iter().position(|r| r.label() == name) }
        }).filter(|&i| new.rows[i].live());
        o.columns = vec![new];
        o.awaited = None;
    }

    /// A field under row `i` for the password `act` asks for, in place of any
    /// other.
    pub(super) fn ask(&mut self, i: usize, act: A, least: usize) -> Effect<A> {
        let Some(column) = self.columns().first() else { return Effect::Nothing };
        let mut rows = column.rows.clone();
        let mut at = i + 1;
        if let Some(other) = field_in(&rows) {
            rows.remove(other);
            at -= usize::from(other < at);
        }
        rows.insert(at, Row::Field(Field::new(act, least)));
        self.reshape(rows);
        if let Some(c) = self.open.as_mut().and_then(|o| o.columns.first_mut()) {
            c.hot = None;
            c.reveal(at);
        }
        Effect::Redraw
    }

    /// Takes the field away.
    fn close_field(&mut self) -> Option<Field<A>> {
        let mut rows = self.columns().first()?.rows.clone();
        let Row::Field(field) = rows.remove(field_in(&rows)?) else { return None };
        self.reshape(rows);
        Some(field)
    }

    fn submit(&mut self) -> Effect<A> {
        if !self.field().is_some_and(|f| f.ready()) {
            return Effect::Nothing;
        }
        self.close_field().map_or(Effect::Nothing, |f| Effect::Say(f.act.answered(f.text)))
    }

    /// Let go at `p` on the field's row `i`.
    pub(super) fn click_field(&mut self, i: usize, p: Spot) -> Effect<A> {
        let Some(column) = self.columns().first() else { return Effect::Nothing };
        let row = column.row(i);
        let Some(field) = self.field() else { return Effect::Nothing };
        match field.hit(row, Spot { x: p.x - row.x, y: p.y - row.y }) {
            Hit::Nothing => Effect::Nothing,
            Hit::Eye => {
                field.plain = !field.plain;
                Effect::Redraw
            }
            Hit::Join => self.submit(),
        }
    }

    /// Adds `text` to the field, if there is one.
    pub fn paste(&mut self, text: &str) -> Effect<A> {
        let Some(field) = self.field() else { return Effect::Nothing };
        field.insert(text);
        Effect::Redraw
    }

    /// A key: `typed` is what it writes, if anything. Goes to the field if
    /// there is one.
    pub fn type_key(&mut self, key: &str, typed: Option<&str>, now: Instant) -> Effect<A> {
        let Some(field) = self.field() else { return self.key(key, now) };
        match (key, typed) {
            ("escape", _) => {
                self.close_field();
                Effect::Redraw
            }
            ("enter", _) => self.submit(),
            ("backspace", _) => {
                field.delete();
                Effect::Redraw
            }
            (_, Some(text)) if text.chars().any(|c| !c.is_control()) => self.paste(text),
            // Going on to another title would throw the password away.
            _ => Effect::Nothing,
        }
    }
}
