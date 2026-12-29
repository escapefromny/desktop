//! The keyboard in an open menu: arrows, Home and End, Return, Escape, and
//! typing the start of a name.
use std::time::Instant;

use super::{leads_on, Effect, Track, WORD};
use crate::menu::rows::Acts;
use crate::menu::head::Head;

impl<A: Acts> Track<A> {
    pub fn key(&mut self, key: &str, now: Instant) -> Effect<A> {
        let n = self.titles.len();
        let Some(o) = &mut self.open else { return Effect::Nothing };
        let (title, pointer) = (o.title, o.pointer);
        o.hold = None;
        if key == "escape" {
            return self.shut();
        }
        if o.stale || o.columns.is_empty() {
            return Effect::Nothing;
        }
        let depth = o.columns.len();
        let column = &mut o.columns[depth - 1];
        if column.head.as_mut().is_some_and(|h| h.key(key)) {
            return Effect::Redraw;
        }
        match key {
            "down" | "up" | "home" | "end" => {
                if key == "home" || key == "end" {
                    column.hot = None;
                }
                let to = column.step(key == "down" || key == "home");
                column.hot = to;
                if let Some(i) = to {
                    column.reveal(i);
                }
                o.awaited = None;
                Effect::Redraw
            }
            "right" => match column.hot.filter(|_| leads_on(column, column.hot)) {
                Some(i) => self.fly(i, true),
                None if n > 1 => self.go((title + 1) % n, true, false, pointer),
                None => Effect::Nothing,
            },
            "left" if depth > 1 => {
                o.columns.pop();
                o.awaited = None;
                Effect::Redraw
            }
            "left" if n > 1 => self.go((title + n - 1) % n, true, false, pointer),
            "enter" | "space" => match column.hot {
                Some(i) => self.choose(depth - 1, i, true),
                None => Effect::Nothing,
            },
            _ if key.chars().count() == 1 => {
                let word = match o.word.take() {
                    Some((w, at)) if now.duration_since(at) < WORD => w + key,
                    _ => key.to_string(),
                }.to_lowercase();
                let found = column.rows.iter().position(|r| r.live() && r.label().to_lowercase().starts_with(&word));
                o.word = Some((word, now));
                let Some(i) = found else { return Effect::Nothing };
                column.hot = Some(i);
                column.reveal(i);
                o.awaited = None;
                Effect::Redraw
            }
            _ => Effect::Nothing,
        }
    }
}
