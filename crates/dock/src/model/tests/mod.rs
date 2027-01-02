//! The dock's state against the protocol's rules (`PROTOCOL.md`, "Host to
//! program") and the pointer, without windows.
use super::dock::{Dock, Effect, Popup};
use super::frame::label_text;
use super::tile::{self, Kind, Pictures, Tile};
use crate::art::page::Page;
use crate::link::Event;
use crate::protocol::{AppState, Config, Drag, HostMessage, MenuEntry, ProgramMessage, Screen};
use std::sync::Arc;
fn app(key: &str, state: AppState) -> Tile {
    Tile {
        key: key.into(),
        name: key.into(),
        kind: Kind::App { state, files: true },
        icon: None,
        drag: Drag::None,
    }
}

fn sep(key: &str) -> Tile {
    Tile {
        key: key.into(),
        name: String::new(),
        kind: Kind::Separator,
        icon: None,
        drag: Drag::None,
    }
}

fn stack(key: &str) -> Tile {
    Tile {
        key: key.into(),
        name: "Downloads".into(),
        kind: Kind::Stack,
        icon: None,
        drag: Drag::None,
    }
}

fn config_with_size(icon_size: u32, magnification: u32, dots: bool, animate: bool) -> Event {
    Event::Host(HostMessage::Config(Config {
        icon_size,
        magnification,
        show_indicators: dots,
        animate_opening: animate,
        opacity: 55,
        grid_opacity: 82,
    }))
}

fn config(magnification: u32, dots: bool, animate: bool) -> Event {
    config_with_size(48, magnification, dots, animate)
}

const SCREEN: Screen = Screen {
    width: 1280.0,
    height: 800.0,
    scale: 1.0,
    work: [0.0, 32.0, 1280.0, 704.0],
};

fn screen(s: Screen) -> Event {
    Event::Host(HostMessage::Screen(s))
}

fn page(key: &str) -> Arc<Page> {
    Arc::new(Page {
        key: key.into(),
        title: "T".into(),
        uri: Some("file:///t".into()),
        apps: false,
        usable: true,
        note: None,
        total: 0,
        items: vec![],
        fan: true,
        pile: false,
        scale: 1.0,
    })
}

/// A shown dock of `tiles`.
fn dock(tiles: Vec<Tile>) -> Dock {
    let mut d = Dock::default();
    d.hear(config(88, true, true), 0.0);
    d.hear(screen(SCREEN), 0.0);
    d.hear(Event::Tiles(tiles), 0.0);
    assert!(d.shown());
    d
}

fn says(effects: &[Effect]) -> Vec<ProgramMessage> {
    effects
        .iter()
        .filter_map(|e| {
            if let Effect::Say(m) = e {
                Some(m.clone())
            } else {
                None
            }
        })
        .collect()
}

fn kinds(effects: &[Effect]) -> Vec<&'static str> {
    effects
        .iter()
        .map(|e| match e {
            Effect::Say(_) => "say",
            Effect::Show => "show",
            Effect::Resize => "resize",
            Effect::Dismiss => "dismiss",
            Effect::CloseView => "close-view",
            Effect::OpenMenu { .. } => "open-menu",
            Effect::OpenStack(_) => "open-stack",
            Effect::Lift => "lift",
            Effect::Land => "land",
            Effect::Subfolder(_) => "subfolder",
            Effect::Quit(_) => "quit",
        })
        .collect()
}

/// The window's x of tile `i`'s resting centre.
fn at(d: &Dock, i: usize) -> f64 {
    let mut rest = super::dock::track_for(&d.tiles, d.icon_size());
    rest.compute(0.0, 0.0, 1.0);
    d.left() + rest.tiles[i].0
}

/// A left press at `x` on the resting tiles, let go there.
fn click(d: &mut Dock, x: f64, popup: Popup) -> Vec<Effect> {
    let at = (x, d.height() - 30.0);
    let mut effects = d.press(at, popup);
    effects.extend(d.release(at, 0.0));
    effects
}

#[test]
fn nothing_shows_until_config_screen_and_tiles_have_come_in_any_order() {
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
        let mut d = Dock::default();
        let mut shows = 0;
        for (n, &i) in order.iter().enumerate() {
            let event = match i {
                0 => config(0, false, false),
                1 => screen(SCREEN),
                _ => Event::Tiles(vec![]),
            };
            let effects = d.hear(event, 0.0);
            shows += kinds(&effects).iter().filter(|k| **k == "show").count();
            assert_eq!(d.shown(), n == 2, "{order:?}");
        }
        assert_eq!(shows, 1);
        assert!(
            kinds(&d.hear(Event::Tiles(vec![]), 0.0)).is_empty(),
            "shown once"
        );
    }
}

#[test]
fn a_ping_is_answered_in_order_after_what_came_before_it() {
    let mut d = Dock::default();
    let mut seen = vec![];
    let events = vec![
        Event::Tiles(vec![app("a", AppState::Running)]),
        Event::Host(HostMessage::Ping { id: 7 }),
        config(88, true, true),
        Event::Host(HostMessage::Ping { id: 8 }),
    ];
    for e in events {
        for m in says(&d.hear(e, 0.0)) {
            seen.push((m, d.tiles.len(), d.config.is_some()));
        }
    }
    let pong = |id| ProgramMessage::Pong { id };
    assert_eq!(seen, [(pong(7), 1, false), (pong(8), 1, true)]);
}

#[test]
fn the_end_of_stdin_quits_and_a_read_error_quits_as_a_failure() {
    let status = |event| match Dock::default().hear(event, 0.0).as_slice() {
        [Effect::Quit(code)] => *code,
        other => panic!("{:?}", kinds(other)),
    };
    assert_eq!(status(Event::End), crate::exit::OK);
    assert_eq!(status(Event::Failed), crate::exit::FAILURE);
}

#[test]
fn launched_and_starting_bounce_only_when_opening_animates() {
    let mut d = dock(vec![
        app("a", AppState::Stopped),
        app("b", AppState::Stopped),
    ]);
    d.hear(Event::Host(HostMessage::Launched { key: "a".into() }), 10.0);
    d.hear(
        Event::Host(HostMessage::Launched { key: "gone".into() }),
        10.0,
    );
    assert_eq!(d.bounces.keys().collect::<Vec<_>>(), ["a"]);
    d.hear(config(88, true, false), 20.0);
    assert!(d.bounces.is_empty(), "turning it off stops what bounces");
    d.hear(
        Event::Tiles(vec![
            app("a", AppState::Starting),
            app("b", AppState::Stopped),
        ]),
        30.0,
    );
    d.hear(Event::Host(HostMessage::Launched { key: "b".into() }), 30.0);
    assert!(d.bounces.is_empty());
}

#[test]
fn a_bounce_lands_when_the_app_runs_or_stops_but_not_before() {
    let mut d = dock(vec![
        app("a", AppState::Stopped),
        app("b", AppState::Stopped),
    ]);
    d.hear(Event::Host(HostMessage::Launched { key: "a".into() }), 0.0);
    d.hear(
        Event::Tiles(vec![
            app("a", AppState::Stopped),
            app("b", AppState::Starting),
        ]),
        100.0,
    );
    assert_eq!(
        (d.bounces["a"].1, d.bounces["b"].1),
        (None, None),
        "still stopped: still launching"
    );
    d.hear(
        Event::Tiles(vec![
            app("a", AppState::Running),
            app("b", AppState::Stopped),
        ]),
        700.0,
    );
    assert_eq!(
        (d.bounces["a"].1, d.bounces["b"].1),
        (Some(700.0), Some(700.0))
    );
    // Each lands at the end of its hop under way: b's (started at 100)
    // ends at 700, a's at 1200.
    let _ = d.frame(699.0, false);
    assert_eq!(d.bounces.len(), 2);
    let _ = d.frame(700.0, false);
    assert_eq!(d.bounces.keys().collect::<Vec<_>>(), ["a"]);
    let _ = d.frame(1200.0, false);
    assert!(d.bounces.is_empty());
}

#[test]
fn a_gap_anywhere_is_bounded_and_a_new_order_closes_it() {
    let mut d = dock(vec![
        app("a", AppState::Stopped),
        app("b", AppState::Stopped),
    ]);
    d.hear(Event::Host(HostMessage::Gap(Some(u32::MAX))), 0.0);
    let _ = d.frame(1000.0, false);
    assert_eq!(d.gap.total(), crate::geometry::gap::WIDTH);
    d.hear(
        Event::Tiles(vec![
            app("a", AppState::Stopped),
            app("b", AppState::Stopped),
        ]),
        1000.0,
    );
    assert_eq!(
        d.gap.total(),
        crate::geometry::gap::WIDTH,
        "the same tiles keep it"
    );
    d.hear(
        Event::Tiles(vec![
            app("c", AppState::Stopped),
            app("a", AppState::Stopped),
            app("b", AppState::Stopped),
        ]),
        1000.0,
    );
    assert_eq!(d.gap.total(), 0.0, "what was dropped fills it");
    d.hear(Event::Host(HostMessage::Gap(Some(0))), 1000.0);
    d.hear(Event::Host(HostMessage::Gap(None)), 1000.0);
    let _ = d.frame(5000.0, false);
    assert_eq!(d.gap.total(), 0.0);
}

#[test]
fn a_page_is_kept_until_tiles_without_its_key_come() {
    let mut d = Dock::default();
    d.hear(Event::Stack(page("stack:/d")), 0.0);
    d.hear(config(88, true, true), 0.0);
    d.hear(screen(SCREEN), 0.0);
    d.hear(Event::Tiles(vec![stack("stack:/d")]), 0.0);
    let x = at(&d, 0);
    assert_eq!(
        kinds(&click(&mut d, x, Popup::None)),
        ["open-stack"],
        "a page may come before its tile"
    );
    d.hear(Event::Tiles(vec![stack("stack:/other")]), 0.0);
    d.hear(Event::Tiles(vec![stack("stack:/d")]), 0.0);
    assert!(
        click(&mut d, x, Popup::None).is_empty(),
        "gone with the tiles that dropped it"
    );
}

mod carry;
mod carrying;
mod faces;
mod frame;
mod menu;
mod menu_bounds;
mod pages;
mod pointer;
