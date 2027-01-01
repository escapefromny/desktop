//! What the dock keeps of what the host sent, bounded: stack pages (every
//! one its tiles name, and a few that came before their tiles, as
//! `PROTOCOL.md`, "Host to program" says) and the apps' last states.
use super::*;
use crate::art::icons::Icon;
use crate::art::page::{Item, Label};
use crate::art::picture;
use crate::art::text::Line;
use crate::geometry::fit::Fit;
use crate::model::dock::{UNNAMED_BYTES, UNNAMED_PAGES};
use crate::protocol::Does;
use image::RgbaImage;

const MIB: usize = 1 << 20;

/// A picture of `bytes` pixels' worth (a multiple of 4).
fn pixels(bytes: usize) -> crate::art::Picture {
    picture(RgbaImage::new((bytes / 4) as u32, 1))
}

fn item(bitmap: &crate::art::Picture, icon: &crate::art::Picture) -> Item {
    let line = Line {
        width: 1.0,
        height: 1.0,
        ascent: 1.0,
        svg: "<svg/>".into(),
        size: 13.0,
        text: "item".into(),
    };
    Item {
        id: "id".into(),
        name: "name".into(),
        icon: Some(Icon {
            dark: None,
            image: icon.clone(),
            fit: Fit::NONE,
        }),
        does: Does::Open,
        label: Label {
            line,
            bitmap: Some(bitmap.clone()),
        },
    }
}

/// A page for `key` of `mib` items, each with 1 MiB of label (one bitmap
/// shared, so the test holds 1 MiB, though the page counts as if each had
/// its own, as pages made from the host's do).
fn heavy(key: &str, mib: usize) -> Arc<Page> {
    let (bitmap, icon) = (pixels(MIB), pixels(4));
    let mut p = (*page(key)).clone();
    p.items = (0..mib).map(|_| item(&bitmap, &icon)).collect();
    Arc::new(p)
}

/// A page for `key` that holds exactly `bytes`: items of 1 MiB (shared, as
/// in [`heavy`]), and its note makes up the rest.
fn weighing(key: &str, bytes: usize) -> Arc<Page> {
    let mut p = (*page(key)).clone();
    p.note = Some(String::new());
    let empty = p.bytes();
    let (bitmap, icon) = (pixels(MIB), pixels(4));
    p.items = vec![item(&bitmap, &icon)];
    let each = p.bytes() - empty;
    p.items = vec![item(&bitmap, &icon); (bytes - empty) / each];
    p.note = Some("n".repeat(bytes - p.bytes()));
    assert_eq!(p.bytes(), bytes);
    Arc::new(p)
}

/// What the pages for keys no tile has hold, but the one for `latest`.
fn older(d: &Dock, latest: &str) -> usize {
    let named = |k: &str| d.tiles.iter().any(|t| t.key == k);
    let strays = d.pages.iter().filter(|(k, _)| !named(k) && *k != latest);
    strays.map(|(_, p)| p.bytes()).sum()
}

#[test]
fn a_page_weighs_its_text_and_pixels_each_icon_once() {
    let empty = page("k").bytes();
    assert!(empty >= size_of::<Page>() + "k".len() + "T".len());
    let (bitmap, icon) = (pixels(4096), pixels(400));
    let mut p = (*page("k")).clone();
    p.items = vec![item(&bitmap, &icon)];
    let one = p.bytes();
    assert!(one >= empty + 4096 + 400 + "id".len() + "name".len() + "item".len());
    // A second item: its own label, the same icon.
    p.items.push(item(&bitmap, &icon));
    assert_eq!(p.bytes(), 2 * one - empty - 400);
    // Another icon counts.
    p.items.push(item(&bitmap, &pixels(400)));
    assert_eq!(p.bytes(), 3 * one - 2 * empty - 400);
    p.title = "T".repeat(1001);
    let all = 3 * one - 2 * empty - 400 + 1000;
    assert_eq!(p.bytes(), all);
    // Each of an item's texts counts, byte for byte.
    let i = &mut p.items[0];
    i.id.push_str(&"i".repeat(10));
    i.name.push_str(&"n".repeat(20));
    i.label.line.text.push_str(&"t".repeat(30));
    i.label.line.svg = format!("{}{}", i.label.line.svg, " ".repeat(40)).into();
    assert_eq!(p.bytes(), all + 100);
}

#[test]
fn pages_for_keys_no_tile_has_are_bounded_by_what_they_hold() {
    let mut d = dock(vec![stack("named")]);
    // A named page holds what it holds: it is never pushed out.
    d.hear(Event::Stack(heavy("named", 100)), 0.0);
    // Pages of 9 MiB for ever-new keys.
    for i in 0..30 {
        let key = format!("stray {i}");
        d.hear(Event::Stack(heavy(&key, 9)), 0.0);
        assert!(d.pages.contains_key(&key), "the latest is kept");
        assert!(older(&d, &key) <= UNNAMED_BYTES, "{i}: {}", older(&d, &key));
    }
    assert!(d.pages.contains_key("named"));
    // As many older ones as fit: 7 of 9 MiB in 64 MiB, the latest first.
    let kept = UNNAMED_BYTES / heavy("x", 9).bytes();
    assert_eq!(kept, 7);
    assert_eq!(d.pages.len(), 1 + kept + 1);
    assert!(d.pages.contains_key(&format!("stray {}", 29 - kept)));
    assert!(!d.pages.contains_key(&format!("stray {}", 28 - kept)));
}

#[test]
fn the_latest_page_is_kept_however_much_it_holds() {
    let mut d = dock(vec![]);
    d.hear(Event::Stack(heavy("small", 1)), 0.0);
    d.hear(Event::Stack(heavy("huge", 2 * UNNAMED_BYTES / MIB)), 0.0);
    assert!(d.pages.contains_key("huge"));
    assert!(
        d.pages.contains_key("small"),
        "1 MiB older is within the bound"
    );
    d.hear(Event::Stack(page("next")), 0.0);
    assert_eq!(
        d.pages.keys().collect::<Vec<_>>(),
        ["next"],
        "huge is older"
    );
    // Its tiles still adopt it, as any page that came first.
    d.hear(Event::Tiles(vec![stack("next")]), 0.0);
    assert!(d.pages.contains_key("next"));
}

#[test]
fn older_pages_are_kept_up_to_the_byte_and_not_past_it() {
    for (over, first_kept) in [(0, true), (1, false)] {
        let mut d = dock(vec![]);
        let half = UNNAMED_BYTES / 2;
        d.hear(Event::Stack(weighing("first", half)), 0.0);
        let second = UNNAMED_BYTES - half + over;
        d.hear(Event::Stack(weighing("second", second)), 0.0);
        assert!(d.pages.contains_key("first"), "older is half the bound");
        d.hear(Event::Stack(page("latest")), 0.0);
        assert_eq!(d.pages.contains_key("first"), first_kept, "over by {over}");
        assert!(d.pages.contains_key("second") && d.pages.contains_key("latest"));
    }
}

#[test]
fn pages_for_keys_no_tile_has_are_bounded_and_the_latest_kept() {
    let mut d = dock(vec![stack("named")]);
    d.hear(Event::Stack(page("named")), 0.0);
    // A host that sends pages for ever-new keys, and never tiles for them.
    for i in 0..10 * UNNAMED_PAGES {
        d.hear(Event::Stack(page(&format!("stray {i}"))), 0.0);
        assert!(d.pages.len() <= UNNAMED_PAGES + 1, "{} kept", d.pages.len());
    }
    assert_eq!(d.pages.len(), UNNAMED_PAGES + 1);
    assert!(
        d.pages.contains_key("named"),
        "a named page is never pushed out"
    );
    let last = 10 * UNNAMED_PAGES - 1;
    let first_kept = last + 1 - UNNAMED_PAGES;
    assert!(d.pages.contains_key(&format!("stray {last}")));
    assert!(d.pages.contains_key(&format!("stray {first_kept}")));
    assert!(!d.pages.contains_key(&format!("stray {}", first_kept - 1)));
}

#[test]
fn a_page_sent_again_is_kept_as_the_latest() {
    let mut d = dock(vec![]);
    d.hear(Event::Stack(page("early")), 0.0);
    for i in 0..UNNAMED_PAGES - 1 {
        d.hear(Event::Stack(page(&format!("stray {i}"))), 0.0);
    }
    // Sent again: now the newest, so the next stray pushes out stray 0.
    d.hear(Event::Stack(page("early")), 0.0);
    d.hear(Event::Stack(page("one more")), 0.0);
    assert_eq!(d.pages.len(), UNNAMED_PAGES);
    assert!(d.pages.contains_key("early"));
    assert!(!d.pages.contains_key("stray 0"));
}

#[test]
fn tiles_adopt_a_page_that_came_first_and_drop_the_rest() {
    let mut d = dock(vec![]);
    for i in 0..UNNAMED_PAGES {
        d.hear(Event::Stack(page(&format!("stray {i}"))), 0.0);
    }
    d.hear(Event::Tiles(vec![stack("stray 3")]), 0.0);
    assert_eq!(d.pages.keys().collect::<Vec<_>>(), ["stray 3"]);
    // Adopted: a flood of strays no longer counts it among them.
    for i in 0..2 * UNNAMED_PAGES {
        d.hear(Event::Stack(page(&format!("later {i}"))), 0.0);
    }
    assert!(d.pages.contains_key("stray 3"));
    assert_eq!(d.pages.len(), UNNAMED_PAGES + 1);
}

#[test]
fn app_states_are_kept_only_for_the_tiles_there_are() {
    let mut d = dock(vec![]);
    for i in 0..1000 {
        let tiles = vec![
            app("kept", AppState::Running),
            app(&format!("app {i}"), AppState::Running),
        ];
        d.hear(Event::Tiles(tiles), 0.0);
        assert!(d.states.len() <= 2, "{} states", d.states.len());
    }
    d.hear(Event::Tiles(vec![stack("s")]), 0.0);
    assert!(d.states.is_empty());
}
