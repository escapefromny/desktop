//! Draws what a menu has above its rows.
use gpui::{div, prelude::*, px, AnyElement, Div};

use super::bar::art::speaker;
use super::style;
use efnyui::art::sign;
use crate::calendar::{Button, Month, BUTTONS, CELL};
use efnyui::menu::column::INSET;
use efnyui::geometry::Rect;
use efnyui::theme::Theme;
use crate::head::Head;
use crate::slider::{Slider, KNOB, SPEAKER, TRACK};
use crate::sound::Sound;

/// Today's circle.
const ROUND: f32 = 26.0;

pub fn draw(head: &Head, theme: &Theme) -> AnyElement {
    match head {
        Head::Calendar(month) => calendar(month, theme).into_any_element(),
        Head::Volume(slider) => volume(*slider, theme).into_any_element(),
    }
}

fn volume(s: Slider, theme: &Theme) -> impl IntoElement {
    let (level, number) = s.shown();
    let sound = Sound { level: s.level, muted: s.muted, outputs: vec![] };
    let end = TRACK.x + TRACK.w * level;
    let bar = |w, color| div().absolute().left(px(TRACK.x)).top(px(TRACK.y)).w(px(w)).h(px(TRACK.h)).rounded_full().bg(color);
    div().size_full().relative()
        .child(at(SPEAKER).rounded(px(6.)).hover(|s| s.bg(theme.hover)).child(speaker(sound.waves(), 20.0, theme.text)))
        .child(bar(TRACK.w, theme.trough))
        .child(bar(TRACK.w * level, theme.hot))
        .child(
            div().absolute().left(px(end - KNOB / 2.)).top(px(TRACK.y + (TRACK.h - KNOB) / 2.)).size(px(KNOB))
                .rounded_full().bg(theme.knob).shadow_sm(),
        )
        .child(
            div().absolute().right(px(8.)).top_0().h_full().flex().items_center().text_size(px(style::KEYS_SIZE))
                .text_color(theme.faint).child(number),
        )
}

fn at(r: Rect) -> Div {
    div().absolute().left(px(r.x)).top(px(r.y)).w(px(r.w)).h(px(r.h)).flex().items_center().justify_center()
}

fn calendar(month: &Month, theme: &Theme) -> impl IntoElement {
    let buttons = BUTTONS.map(|b| {
        let art = match b {
            Button::Back => style::BACK,
            Button::Today => style::DOT,
            Button::Next => style::NEXT,
        };
        at(b.rect()).rounded(px(6.)).hover(|s| s.bg(theme.hover)).child(sign(art, theme.text))
    });
    let weekdays = month.weekdays().into_iter().map(|(name, r)| at(r).text_size(px(12.)).text_color(theme.faint).child(name));
    let days = month.days().into_iter().map(|d| {
        let number = d.date.day().to_string();
        let cell = at(d.rect);
        if d.today {
            let round = div().size(px(ROUND)).rounded_full().bg(theme.hot).text_color(theme.on_hot).flex().items_center().justify_center();
            return cell.child(round.child(number));
        }
        cell.text_color(if d.inside { theme.text } else { theme.dim }).child(number)
    });
    let name = month.name();
    div().size_full().relative()
        .child(div().absolute().left(px(INSET)).top_0().h(px(CELL.1 + 4.)).flex().items_center().text_size(px(style::TITLE_SIZE)).child(name))
        .children(buttons)
        .children(weekdays)
        .children(days)
}
