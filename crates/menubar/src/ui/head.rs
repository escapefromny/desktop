//! Draws what a menu has above its rows.
use gpui::{div, prelude::*, px, rgba, AnyElement, Div};

use super::bar::art::speaker;
use super::style;
use efnyui::art::sign;
use crate::calendar::{Button, Month, BUTTONS, CELL};
use efnyui::menu::column::INSET;
use efnyui::geometry::Rect;
use crate::head::Head;
use crate::slider::{Slider, KNOB, SPEAKER, TRACK};
use crate::sound::Sound;

/// Today's circle.
const ROUND: f32 = 26.0;

pub fn draw(head: &Head) -> AnyElement {
    match head {
        Head::Calendar(month) => calendar(month).into_any_element(),
        Head::Volume(slider) => volume(*slider).into_any_element(),
    }
}

fn volume(s: Slider) -> impl IntoElement {
    let (level, number) = s.shown();
    let sound = Sound { level: s.level, muted: s.muted, outputs: vec![] };
    let end = TRACK.x + TRACK.w * level;
    let bar = |w, color| div().absolute().left(px(TRACK.x)).top(px(TRACK.y)).w(px(w)).h(px(TRACK.h)).rounded_full().bg(rgba(color));
    div().size_full().relative()
        .child(at(SPEAKER).rounded(px(6.)).hover(|s| s.bg(rgba(style::TITLE_HOT))).child(speaker(sound.waves(), 20.0)))
        .child(bar(TRACK.w, style::TITLE_HOT))
        .child(bar(TRACK.w * level, style::HOT))
        .child(
            div().absolute().left(px(end - KNOB / 2.)).top(px(TRACK.y + (TRACK.h - KNOB) / 2.)).size(px(KNOB))
                .rounded_full().bg(gpui::white()).shadow_sm(),
        )
        .child(
            div().absolute().right(px(8.)).top_0().h_full().flex().items_center().text_size(px(style::KEYS_SIZE))
                .text_color(rgba(style::FAINT)).child(number),
        )
}

fn at(r: Rect) -> Div {
    div().absolute().left(px(r.x)).top(px(r.y)).w(px(r.w)).h(px(r.h)).flex().items_center().justify_center()
}

fn calendar(month: &Month) -> impl IntoElement {
    let buttons = BUTTONS.map(|b| {
        let art = match b {
            Button::Back => style::BACK,
            Button::Today => style::DOT,
            Button::Next => style::NEXT,
        };
        at(b.rect()).rounded(px(6.)).hover(|s| s.bg(rgba(style::TITLE_HOT))).child(sign(art, style::TEXT))
    });
    let weekdays = month.weekdays().into_iter().map(|(name, r)| at(r).text_size(px(12.)).text_color(rgba(style::FAINT)).child(name));
    let days = month.days().into_iter().map(|d| {
        let number = d.date.day().to_string();
        let cell = at(d.rect);
        if d.today {
            let round = div().size(px(ROUND)).rounded_full().bg(rgba(style::HOT)).flex().items_center().justify_center();
            return cell.child(round.child(number));
        }
        cell.text_color(rgba(if d.inside { style::TEXT } else { style::DIM })).child(number)
    });
    let name = month.name();
    div().size_full().relative()
        .child(div().absolute().left(px(INSET)).top_0().h(px(CELL.1 + 4.)).flex().items_center().text_size(px(style::TITLE_SIZE)).child(name))
        .children(buttons)
        .children(weekdays)
        .children(days)
}
