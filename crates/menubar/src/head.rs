//! What a menu can have above its rows. Places are from its own top left.
use gpui::AnyElement;

use crate::calendar::{self, Month};
use efnyui::geometry::Spot;
use efnyui::theme::Theme;
use crate::rows::Act;
use crate::slider::{self, Slider};
use crate::sound::Wish;
use crate::ui::head;

#[derive(Clone, Debug, PartialEq)]
pub enum Head {
    Calendar(Month),
    Volume(Slider),
}

type Did = efnyui::menu::head::Did<Act>;

fn said(wish: Option<Wish>) -> Did {
    wish.map_or(Did::Nothing, |w| Did::Said(Act::Sound(w)))
}

impl efnyui::menu::head::Head<Act> for Head {
    fn size(&self) -> (f32, f32) {
        match self {
            Head::Calendar(_) => calendar::SIZE,
            Head::Volume(_) => slider::SIZE,
        }
    }

    fn press(&mut self, p: Spot) -> Option<Did> {
        match self {
            Head::Calendar(_) => None,
            Head::Volume(slider) => slider.press(p).map(|w| Did::Said(Act::Sound(w))),
        }
    }

    fn drag(&mut self, p: Spot) -> Did {
        match self {
            Head::Calendar(_) => Did::Nothing,
            Head::Volume(slider) => said(slider.drag(p)),
        }
    }

    fn click(&mut self, p: Spot) -> Did {
        match self {
            Head::Calendar(month) => month.click(p).into(),
            Head::Volume(slider) => said(slider.click(p)),
        }
    }

    fn roll(&mut self, dy: f32) -> Did {
        match self {
            Head::Calendar(month) => month.roll(dy).into(),
            Head::Volume(slider) => said(slider.roll(dy)),
        }
    }

    fn key(&mut self, key: &str) -> bool {
        match (self, key) {
            (Head::Calendar(month), "pageup") => month.go(-1),
            (Head::Calendar(month), "pagedown") => month.go(1),
            _ => return false,
        }
        true
    }

    fn renew(&mut self, new: &Head) {
        if let (Head::Volume(slider), Head::Volume(new)) = (self, new) {
            *slider = *new;
        }
        // The calendar stays on the page it was turned to.
    }

    fn draw(&self, theme: &Theme) -> AnyElement {
        head::draw(self, theme)
    }
}
