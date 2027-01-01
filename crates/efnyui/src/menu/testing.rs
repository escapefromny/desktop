//! A program's menus, for the tests.
use gpui::{div, prelude::*, AnyElement};

use super::column::Metrics;
use super::field::Secret;
use super::head::{Did, Head};
use super::rows::{Acts, Mark, Row, Source};
use crate::geometry::{rect, Spot};
use crate::theme::Theme;

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    It(String),
    On(bool),
    Level(f32),
    /// Joins this, once it has the password.
    Ask(String),
    Join(String, Option<Secret>),
}

impl Acts for Do {
    type Head = Knob;
    type Art = ();

    fn asks(&self) -> Option<usize> {
        matches!(self, Do::Ask(_)).then_some(8)
    }

    fn answered(&self, password: Secret) -> Do {
        match self {
            Do::Ask(name) => Do::Join(name.clone(), Some(password)),
            other => other.clone(),
        }
    }
}

/// A slider: its level is how far along it is held.
#[derive(Clone, Debug, PartialEq)]
pub struct Knob(pub f32);

pub const KNOB: (f32, f32) = (200.0, 40.0);

impl Head<Do> for Knob {
    fn size(&self) -> (f32, f32) {
        KNOB
    }

    fn press(&mut self, p: Spot) -> Option<Did<Do>> {
        (p.y < KNOB.1 / 2.0).then(|| self.drag(p))
    }

    fn drag(&mut self, p: Spot) -> Did<Do> {
        self.0 = (p.x / KNOB.0).clamp(0.0, 1.0);
        Did::Said(Do::Level(self.0))
    }

    fn click(&mut self, _: Spot) -> Did<Do> {
        Did::Changed
    }

    fn roll(&mut self, _: f32) -> Did<Do> {
        Did::Changed
    }

    fn key(&mut self, key: &str) -> bool {
        key == "pageup"
    }

    fn renew(&mut self, new: &Knob) {
        self.clone_from(new);
    }

    fn draw(&self, _: &Theme) -> AnyElement {
        div().into_any_element()
    }
}

/// Ten to a letter.
pub fn metrics(w: f32, h: f32) -> Metrics {
    let wide = |s: &str| s.chars().count() as f32 * 10.0;
    Metrics { label: Box::new(wide), keys: Box::new(wide), room: rect(0.0, 32.0, w, h) }
}

pub fn item(label: &str) -> Row<Do> {
    Row::Item { label: label.into(), keys: String::new(), mark: Mark::None, act: Some(Do::It(label.into())) }
}

pub fn sub(label: &str, rows: Vec<Row<Do>>) -> Row<Do> {
    Row::Submenu { label: label.into(), source: Source::Rows(rows) }
}
