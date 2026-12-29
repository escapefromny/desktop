//! What the bar has above its rows and asks in them, in an open menu.
use std::time::Instant;

use efnyui::geometry::{rect, spot, Spot};
use efnyui::menu::column::Metrics;
use efnyui::menu::field::Secret;
use efnyui::menu::track::Effect;

use super::*;
use crate::calendar::{Button, Month};
use crate::head::Head;
use crate::rows::{Mark, Row, Source};
use crate::slider::{self, Slider};
use crate::sound::Wish;
use crate::wifi;

const FILE: Spot = spot(10.0, 10.0);
const VIEW: Spot = spot(110.0, 10.0);
const AWAY: Spot = spot(900.0, 700.0);

fn item(label: &str) -> Row {
    Row::Item { label: label.into(), keys: String::new(), mark: Mark::None, act: Some(Act::Url(label.into())) }
}

fn bar() -> Track {
    let wide = |s: &str| s.chars().count() as f32 * 10.0;
    let mut t = Track::new(Metrics { label: Box::new(wide), keys: Box::new(wide), room: rect(0.0, 32.0, 1000.0, 800.0) });
    for i in 0..3u8 {
        t.titles.push(Title { label: format!("t{i}"), art: Art::None, rect: rect(f32::from(i) * 50.0, 0.0, 50.0, 32.0), source: Source::Rows(vec![item("a")]) });
    }
    t
}

fn on(t: &Track, column: usize, row: usize) -> Spot {
    let r = t.columns()[column].row(row);
    spot(r.x + 5.0, r.y + 5.0)
}

fn hot(t: &Track) -> Vec<Option<usize>> {
    t.columns().iter().map(|c| c.hot).collect()
}

#[test]
fn a_network_that_asks_gets_its_password() {
    let mut t = bar();
    let network = |name: &str, act| Row::Network { label: name.into(), note: String::new(), waves: 3, locked: true, mark: Mark::None, act };
    let known = Act::Wifi(wifi::Wish::Join { ssid: b"home".to_vec(), password: None });
    t.titles[2].source = Source::Rows(vec![network("home", known.clone()), network("cafe", Act::AskPassword { ssid: b"cafe".to_vec(), least: 8 })]);
    t.press(VIEW);
    t.release(VIEW);
    assert_eq!(t.release(on(&t, 0, 0)), Effect::Say(known));
    assert_eq!(t.release(on(&t, 0, 1)), Effect::Redraw);
    t.paste("pass");
    assert_eq!(t.type_key("enter", None, Instant::now()), Effect::Nothing, "too short to be right");
    t.paste("word");
    let sent = wifi::Wish::Join { ssid: b"cafe".to_vec(), password: Some(Secret("password".into())) };
    assert_eq!((t.type_key("enter", None, Instant::now()), t.title()), (Effect::Say(Act::Wifi(sent)), Some(2)));
}

#[test]
fn the_calendar_turns_its_pages_and_stays_open() {
    let mut t = bar();
    let now = Instant::now();
    let month = Month::new(jiff::civil::date(2026, 12, 22), jiff::civil::Weekday::Sunday);
    t.titles[2].source = Source::Headed(Head::Calendar(month), vec![item("Settings")]);
    let name = |t: &Track| match &t.columns()[0].head {
        Some(Head::Calendar(m)) => m.name(),
        _ => panic!(),
    };
    t.press(VIEW);
    t.release(VIEW);
    let (r, b) = (t.columns()[0].head_rect(), Button::Next.rect());
    let next = spot(r.x + b.x + 5.0, r.y + b.y + 5.0);
    t.moved(next, now);
    assert_eq!((t.press(next), t.release(next), name(&t)), (Effect::Nothing, Effect::Redraw, "January 2027".into()));
    assert_eq!((t.wheel(next, -50.0), name(&t)), (Effect::Redraw, "December 2026".into()));
    assert_eq!((t.key("pageup", now), name(&t)), (Effect::Redraw, "November 2026".into()));
    let day = spot(r.x + 20.0, r.y + 100.0);
    assert_eq!((t.press(day), t.release(day)), (Effect::Nothing, Effect::Nothing));
    t.key("down", now);
    assert_eq!(t.key("enter", now), Effect::Do(Act::Url("Settings".into())));
}

/// VIEW's menu is a volume slider over "Speakers" and "Settings".
fn with_volume() -> (Track, Spot) {
    let mut t = bar();
    t.titles[2].source = volume(0.5);
    t.press(VIEW);
    t.release(VIEW);
    let r = t.columns()[0].head_rect();
    (t, spot(r.x + slider::TRACK.x, r.y + slider::TRACK.y + 2.0))
}

fn volume(level: f32) -> Source {
    Source::Headed(Head::Volume(Slider { level, muted: false }), vec![item("Speakers"), item("Settings")])
}

fn level(t: &Track) -> f32 {
    match &t.columns()[0].head {
        Some(Head::Volume(s)) => s.level,
        _ => panic!(),
    }
}

#[test]
fn a_held_knob_follows_the_pointer_anywhere() {
    let (mut t, start) = with_volume();
    let now = Instant::now();
    let say = |l| Effect::Say(Act::Sound(Wish::Level(l)));
    assert!(!t.holds());
    assert_eq!(t.press(start), say(0.0));
    assert!(t.holds());
    assert_eq!(t.moved(spot(start.x + slider::TRACK.w / 4.0, 500.0), now), say(0.25));
    assert_eq!(t.moved(FILE, now), say(0.0), "over another title, which does not open");
    assert_eq!((t.title(), t.left(now), level(&t)), (Some(2), Effect::Nothing, 0.0));
    assert_eq!(t.moved(spot(5000.0, 0.0), now), say(1.0));
    assert_eq!((t.release(AWAY), t.title()), (Effect::Nothing, Some(2)), "letting go anywhere keeps the menu");
    assert!(!t.holds());
    t.moved(on(&t, 0, 0), now);
    assert_eq!((level(&t), hot(&t)), (1.0, vec![Some(0)]), "and lets go of the knob");
}

#[test]
fn an_open_menu_shows_what_changes() {
    let (mut t, start) = with_volume();
    let p = on(&t, 0, 1);
    t.moved(p, Instant::now());
    t.titles[2].source = volume(0.8);
    t.renew();
    assert_eq!((level(&t), hot(&t)), (0.8, vec![Some(1)]));
    t.press(start);
    t.titles[2].source = volume(0.3);
    t.renew();
    assert_eq!(level(&t), 0.0, "not from under the hand that holds it");
}
