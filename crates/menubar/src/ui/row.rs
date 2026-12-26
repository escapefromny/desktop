//! Draws a menu's rows.
use gpui::{div, prelude::*, px, rgba, svg, AnyElement, Div};

use super::bar::art::waves;
use super::style;
use crate::column::{Column, APART, INSET};
use crate::field::{self, Field};
use crate::geometry::Rect;
use crate::rows::{Mark, Row};

/// The switch, and the knob in it.
const SWITCH: (f32, f32) = (36.0, 20.0);
const KNOB: f32 = 16.0;
/// As many letters of a password as there is room for.
const LETTERS: usize = 18;

pub fn sign(art: &'static str, color: u32) -> impl IntoElement {
    svg().path(art).size(px(style::SIGN)).text_color(rgba(color))
}

/// `lit`: with its highlight.
pub fn row(column: &Column, i: usize, lit: bool) -> AnyElement {
    let r = column.row(i);
    let place = div().absolute().left(px(r.x - column.rect.x - 1.)).top(px(r.y - column.rect.y - 1.)).w(px(r.w)).h(px(r.h));
    let row = &column.rows[i];
    match row {
        Row::Separator => {
            let rule = div().w_full().h(px(1.)).bg(rgba(style::MENU_EDGE));
            return place.px(px(INSET)).flex().items_center().child(rule).into_any_element();
        }
        Row::Field(f) => return password(place, r, f).into_any_element(),
        _ => {}
    }
    let hot = lit && column.hot == Some(i);
    let text = match row {
        Row::Info { value, .. } if value.is_empty() => style::FAINT,
        Row::Info { .. } => style::TEXT,
        _ if row.live() => style::TEXT,
        _ => style::DIM,
    };
    let faint = if hot { style::TEXT } else if row.live() { style::FAINT } else { style::DIM };
    let mark = match row {
        Row::Item { mark, .. } | Row::Choice { mark, .. } | Row::Network { mark, .. } => match mark {
            Mark::Check => Some(style::CHECK),
            Mark::Dot => Some(style::DOT),
            Mark::None => None,
        },
        _ => None,
    };
    let small = |words: &str, color| div().ml(px(APART)).text_size(px(style::KEYS_SIZE)).text_color(rgba(color)).child(words.to_string());
    let end = match row {
        Row::Item { keys, .. } | Row::Choice { note: keys, .. } => (!keys.is_empty()).then(|| small(keys, faint).into_any_element()),
        Row::Info { value, .. } => Some(small(value, text).into_any_element()),
        Row::Switch { on, .. } => Some(switch(*on, row.live(), hot).into_any_element()),
        Row::Network { note, waves: n, locked, .. } => Some(
            div().flex().items_center().gap(px(6.)).children((!note.is_empty()).then(|| small(note, faint)))
                .children(locked.then(|| sign(style::LOCK, faint))).child(waves(Some(*n), 16.0)).into_any_element(),
        ),
        _ => Some(sign(style::NEXT, faint).into_any_element()),
    };
    place.px(px(INSET)).flex().items_center().rounded(px(6.)).whitespace_nowrap().text_color(rgba(text))
        .when(hot, |d| d.bg(rgba(style::HOT)))
        .child(div().w(px(column.gutter)).flex_none().children(mark.map(|m| sign(m, text))))
        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().child(row.label().replace('\n', " ")))
        .child(div().flex_none().children(end))
        .into_any_element()
}

fn switch(on: bool, live: bool, hot: bool) -> impl IntoElement {
    let edge = (SWITCH.1 - KNOB) / 2.0;
    let color = match (on, hot) {
        // The highlight is the same blue.
        (true, true) => style::SWITCH_HOT,
        (true, false) => style::SWITCH_ON,
        (false, _) => style::SWITCH_OFF,
    };
    let x = if on { SWITCH.0 - KNOB - edge } else { edge };
    div().relative().w(px(SWITCH.0)).h(px(SWITCH.1)).rounded_full().bg(rgba(color))
        .when(!live, |d| d.opacity(0.4))
        .child(div().absolute().left(px(x)).top(px(edge)).size(px(KNOB)).rounded_full().bg(gpui::white()).shadow_sm())
}

fn password(place: Div, row: Rect, f: &Field) -> impl IntoElement {
    let at = |r: Rect| div().absolute().left(px(r.x)).top(px(r.y)).w(px(r.w)).h(px(r.h)).flex().items_center().justify_center();
    let shown = f.shown(LETTERS);
    let caret = div().w(px(1.5)).h(px(16.)).ml(px(1.)).flex_none().bg(rgba(style::HOT));
    let hint = shown.is_empty().then(|| div().ml(px(4.)).text_color(rgba(style::DIM)).child("Password"));
    let (eye, join) = (field::eye(row), field::join(row));
    let look = if f.plain { style::EYE_OFF } else { style::EYE };
    place
        .child(
            div().absolute().left(px(4.)).top(px(4.)).w(px(join.x - 6.)).h(px(row.h - 8.)).rounded(px(6.)).border_1()
                .border_color(rgba(style::HOT)).bg(rgba(style::FIELD)).px(px(8.)).flex().items_center().whitespace_nowrap().overflow_hidden()
                .child(shown).child(caret).children(hint),
        )
        .child(at(eye).child(svg().path(look).size(px(16.)).text_color(rgba(style::FAINT))))
        .child(at(join).text_color(rgba(if f.ready() { style::LINK } else { style::DIM })).child("Join"))
}
