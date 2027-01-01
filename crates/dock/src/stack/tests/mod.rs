//! The fan and the grid laid out, pressed, keyed, scrolled and closed.
use std::sync::Arc;

use image::{Rgba, RgbaImage};

use super::Target;
use super::fan::{FanBody, Slot};
use super::glass::Glass;
use super::grid::GridBody;
use super::ops::{Op, Outline};
use super::view::{Act, Body, View, first_body};
use crate::art::icons::Icon;
use crate::art::page::{Item, Label, Page};
use crate::art::picture;
use crate::geometry::fit::Fit;
use crate::geometry::{fan, grid};
use crate::protocol::{Does, ProgramMessage, Screen};

const SCREEN: Screen = Screen {
    width: 1280.0,
    height: 800.0,
    scale: 1.0,
    work: [0.0, 32.0, 1280.0, 704.0],
};

const TILE: (f64, f64) = (640.0, 766.0);

fn icon() -> Option<Icon> {
    Some(Icon {
        dark: None,
        image: picture(RgbaImage::from_pixel(69, 69, Rgba([1, 2, 3, 255]))),
        fit: Fit::NONE,
    })
}

fn item(i: usize, does: Does, fan: bool) -> Item {
    let name = format!("item {i}");
    let label = if fan {
        Label::fan(&name)
    } else {
        Label::grid(&name, grid::LABEL_FONT, grid::LABEL_MAX, 1.0)
    };
    Item {
        id: format!("file:///d/{i}"),
        name,
        icon: icon(),
        does,
        label,
    }
}

pub(crate) fn page(n: usize, fan: bool, apps: bool) -> Arc<Page> {
    let does = |i| match i % 3 {
        0 => Does::Open,
        1 => Does::Folder,
        _ => Does::Nothing,
    };
    Arc::new(Page {
        key: "stack:/d".into(),
        title: "Downloads".into(),
        uri: (!apps).then(|| "file:///d".into()),
        apps,
        usable: true,
        note: None,
        total: n + 5,
        items: (0..n).map(|i| item(i, does(i), fan)).collect(),
        fan,
        pile: false,
        scale: 1.0,
    })
}

pub(crate) fn view(p: Arc<Page>) -> View {
    let body = first_body(&p, TILE, &SCREEN);
    let mut v = View::new(p, body, SCREEN, TILE, [0.0, 700.0, 300.0, 100.0]);
    v.start(0.0);
    v
}

fn says(acts: &[Act]) -> Vec<ProgramMessage> {
    acts.iter()
        .filter_map(|a| {
            if let Act::Say(m) = a {
                Some(m.clone())
            } else {
                None
            }
        })
        .collect()
}

/// The centre of fan row `i` at rest.
pub(crate) fn row(i: usize) -> (f64, f64) {
    let (dx, dy, _) = fan::slot(i, 1.0);
    (TILE.0 + dx, TILE.1 + dy)
}

#[test]
fn a_fan_shows_what_fits_then_its_control_and_turns_its_icons_ahead() {
    let f = FanBody::build(&page(20, true, false), TILE, &SCREEN);
    let kinds: Vec<Slot> = f.rows().map(|(s, _)| s).collect();
    let items = fan::room(TILE.1, 32.0).min(20);
    assert_eq!(f.items(), items);
    assert_eq!(kinds.len(), items + 1);
    assert_eq!(kinds.last(), Some(&Slot::Control));
    assert!(f.rows().all(|(_, l)| l.width <= fan::PILL_MAX));
    assert_eq!(f.hit(row(0)), Some(0));
    assert_eq!(f.hit(row(items)), Some(items), "the control");
    assert_eq!(f.hit((0.0, 0.0)), None);
    let (labels, icons) = f.ops(
        1.0,
        fan::opening(1000.0).1,
        Some(Target::Item(0)),
        &Glass::default(),
    );
    assert_eq!(labels.len(), 3 * (items + 1));
    assert_eq!(
        icons.iter().filter(|o| matches!(o, Op::Image(..))).count(),
        items,
        "every icon was turned"
    );
    let (_, moving) = f.ops(0.37, fan::opening(80.0).1, None, &Glass::default());
    assert_eq!(
        moving.iter().filter(|o| matches!(o, Op::Image(..))).count(),
        items,
        "and for the motion"
    );
    assert_eq!(f.step(None, "up"), Some(Target::Item(0)));
    assert_eq!(f.step(Some(Target::Item(0)), "down"), None);
    assert_eq!(f.step(Some(Target::Item(items)), "up"), None);
    assert_eq!(
        f.step(Some(Target::Item(1000)), "down"),
        Some(Target::Item(items))
    );
}

#[test]
fn a_fan_of_nothing_shows_its_note_which_cannot_be_pressed() {
    let mut p = (*page(0, true, false)).clone();
    p.note = Some("Empty".into());
    p.usable = false;
    let f = FanBody::build(&p, TILE, &SCREEN);
    assert_eq!(f.rows().map(|(s, _)| s).collect::<Vec<_>>(), [Slot::Note]);
    assert_eq!((f.hit(row(0)), f.step(None, "up")), (None, None));
    let _ = f.ops(0.5, fan::opening(100.0).1, None, &Glass::default());
}

#[test]
fn a_fan_opens_closes_and_is_done() {
    let mut v = view(page(3, true, false));
    assert_eq!(v.progress(0.0).0, 0.0);
    assert!(!v.done(100.0) && v.done(fan::OPEN_MS));
    assert_eq!(v.progress(10_000.0).0, 1.0);
    assert_eq!(v.close(100.0), [Act::Closing]);
    assert!(v.close(110.0).is_empty(), "once");
    assert!(v.closing() && !v.done(100.0 + 184.0) && v.done(100.0 + 185.0));
    assert!(v.progress(100.0 + 185.0).0 <= 1e-9);
    assert!(
        v.activate(Target::Item(0), 120.0).is_empty(),
        "nothing once closing"
    );
}

#[test]
fn a_view_waits_for_its_first_frame() {
    let p = page(3, false, false);
    let body = first_body(&p, TILE, &SCREEN);
    let mut v = View::new(p, body, SCREEN, TILE, [0.0; 4]);
    assert!(!v.started() && !v.done(1e9));
    v.start(500.0);
    v.start(900.0);
    assert!(!v.done(500.0 + 207.0) && v.done(500.0 + grid::OPEN_MS));
}

#[test]
fn fan_items_open_show_their_folder_or_do_nothing() {
    let key = "stack:/d".to_string();
    let mut v = view(page(3, true, false));
    let open = ProgramMessage::OpenItem {
        key: key.clone(),
        id: "file:///d/0".into(),
    };
    assert_eq!(says(&v.activate(Target::Item(0), 0.0)), [open]);
    let mut v = view(page(3, true, false));
    assert_eq!(
        says(&v.activate(Target::Item(1), 0.0)),
        [ProgramMessage::ShowFolder {
            uri: "file:///d/1".into()
        }]
    );
    let mut v = view(page(3, true, false));
    let acts = v.activate(Target::Item(2), 0.0);
    assert_eq!(acts, [Act::Closing], "a broken link says nothing");
    let mut v = view(page(3, true, false));
    assert_eq!(
        says(&v.activate(Target::Item(3), 0.0)),
        [ProgramMessage::ShowFolder {
            uri: "file:///d".into()
        }]
    );
    let mut v = view(page(3, true, true));
    assert_eq!(
        says(&v.activate(Target::Item(3), 0.0)),
        [ProgramMessage::ShowApps]
    );
}

fn page_inner() -> Arc<Page> {
    page(2, false, false)
}

mod grids;
mod input;
