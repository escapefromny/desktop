//! What a menu can have above its rows, like a calendar. Places are from its
//! own top left.
use std::fmt::Debug;

use gpui::AnyElement;

use super::rows::Acts;
use crate::geometry::Spot;
use crate::theme::Theme;

/// What came of something done to it.
#[derive(Clone, Debug, PartialEq)]
pub enum Did<A> {
    Nothing,
    /// It looks different now.
    Changed,
    /// That, and this is to be done. The menu stays open.
    Said(A),
}

impl<A> From<bool> for Did<A> {
    fn from(changed: bool) -> Did<A> {
        if changed { Did::Changed } else { Did::Nothing }
    }
}

pub trait Head<A>: Clone + Debug + PartialEq + 'static {
    fn size(&self) -> (f32, f32);

    /// Pressed at `p`: what that does if it takes hold of something, which
    /// `drag` then moves until the button is let go.
    fn press(&mut self, p: Spot) -> Option<Did<A>>;

    fn drag(&mut self, p: Spot) -> Did<A>;

    fn click(&mut self, p: Spot) -> Did<A>;

    fn roll(&mut self, dy: f32) -> Did<A>;

    /// Whether it took the key.
    fn key(&mut self, key: &str) -> bool;

    /// Takes over what changed outside, while its menu is open.
    fn renew(&mut self, new: &Self);

    /// In the colours of `theme`.
    fn draw(&self, theme: &Theme) -> AnyElement;
}

/// For menus that are only rows.
#[derive(Clone, Debug, PartialEq)]
pub enum NoHead {}

impl<A: Acts> Head<A> for NoHead {
    fn size(&self) -> (f32, f32) {
        match *self {}
    }

    fn press(&mut self, _: Spot) -> Option<Did<A>> {
        match *self {}
    }

    fn drag(&mut self, _: Spot) -> Did<A> {
        match *self {}
    }

    fn click(&mut self, _: Spot) -> Did<A> {
        match *self {}
    }

    fn roll(&mut self, _: f32) -> Did<A> {
        match *self {}
    }

    fn key(&mut self, _: &str) -> bool {
        match *self {}
    }

    fn renew(&mut self, _: &Self) {
        match *self {}
    }

    fn draw(&self, _: &Theme) -> AnyElement {
        match *self {}
    }
}
