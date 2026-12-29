//! Tiles dragged along the dock, off it, and put back.
use super::*;
use crate::protocol::Drag;

pub(super) fn drags(key: &str, drag: Drag) -> Tile {
    Tile {
        drag,
        ..app(key, AppState::Stopped)
    }
}

fn folder(key: &str, drag: Drag) -> Tile {
    Tile { drag, ..stack(key) }
}

/// Show Apps, three pinned apps, two that only run, the stacks and Trash.
pub(super) fn full() -> Vec<Tile> {
    vec![
        app("show-apps", AppState::Stopped),
        drags("a", Drag::Pinned),
        drags("b", Drag::Pinned),
        drags("c", Drag::Pinned),
        drags("x", Drag::Pin),
        drags("y", Drag::Pin),
        sep("sep"),
        folder("apps", Drag::Remove),
        folder("s", Drag::Stack),
        folder("t", Drag::Stack),
        app("trash", AppState::Stopped),
    ]
}

pub(super) fn keys(d: &Dock) -> String {
    let keys: Vec<_> = d.tiles.iter().map(|t| t.key.as_str()).collect();
    keys.join(" ")
}

pub(super) const ORDER: &str = "show-apps a b c x y sep apps s t trash";

pub(super) fn index(d: &Dock, key: &str) -> usize {
    d.tiles.iter().position(|t| t.key == key).expect(key)
}

/// A height on the resting tiles.
pub(super) fn on(d: &Dock) -> f64 {
    d.height() - 30.0
}

/// Presses `key`'s tile and moves off with it by a tile's width at most.
pub(super) fn lift(d: &mut Dock, key: &str) -> f64 {
    let (x, y) = (at(d, index(d, key)), on(d));
    assert!(d.press((x, y), Popup::None).is_empty());
    assert_eq!(
        kinds(&d.pointer((x + 6.0, y), true, 0.0)),
        ["lift"],
        "{key}"
    );
    x
}

pub(super) fn arranged(key: &str, before: Option<&str>) -> ProgramMessage {
    ProgramMessage::Arrange {
        key: key.into(),
        before: before.map(Into::into),
    }
}

/// Where the resting tiles `i - 1` and `i` meet, in the window.
pub(super) fn seam(d: &Dock, i: usize) -> f64 {
    d.left() + d.track.edge(i)
}

#[test]
fn a_press_is_a_click_until_it_moves_far_enough() {
    let mut d = dock(full());
    let (x, y) = (at(&d, 1), on(&d));
    d.press((x, y), Popup::None);
    assert!(d.pointer((x + 5.9, y), true, 0.0).is_empty());
    assert!(d.carried().is_none());
    assert_eq!(
        says(&d.release((x + 5.9, y), 0.0)),
        [ProgramMessage::Click { key: "a".into() }]
    );
    assert!(
        d.release((x, y), 0.0).is_empty(),
        "a release alone is nothing"
    );
    // Let go elsewhere, it is not a click: on another tile, or above.
    d.press((at(&d, 0), y), Popup::None);
    assert!(d.release((x, y), 0.0).is_empty());
    d.press((x, y), Popup::None);
    assert!(d.release((x, 0.0), 0.0).is_empty());
}

#[test]
fn what_stays_is_never_lifted_but_still_clicked() {
    let mut d = dock(full());
    for key in ["show-apps", "trash"] {
        let (x, y) = (at(&d, index(&d, key)), on(&d));
        d.press((x, y), Popup::None);
        assert!(d.pointer((x + 10.0, y), true, 0.0).is_empty(), "{key}");
        assert_eq!(
            says(&d.release((x + 10.0, y), 0.0)),
            [ProgramMessage::Click { key: key.into() }]
        );
    }
    let (x, y) = (at(&d, index(&d, "sep")), on(&d));
    d.press((x, y), Popup::None);
    assert!(d.pointer((x + 50.0, y), true, 0.0).is_empty());
    assert_eq!(keys(&d), ORDER);
}

#[test]
fn lifting_and_dropping_where_it_was_never_moves_the_others() {
    let mut d = dock(full());
    let back = |d: &mut Dock| d.frame(5000.0, false).back;
    let rest = back(&mut d);
    let icons = |d: &Dock| {
        let shift = |i: usize| d.track.tiles[i].0 + d.left() + d.gap.shift(i);
        (0..d.tiles.len())
            .map(|i| (d.tiles[i].key.clone(), shift(i)))
            .collect::<Vec<_>>()
    };
    let before = icons(&d);
    let x = lift(&mut d, "b");
    assert_eq!(back(&mut d), rest, "the dock is as long as it was");
    let mut want = before.clone();
    want.retain(|(k, _)| k != "b");
    for ((k, was), (l, is)) in want.iter().zip(icons(&d)) {
        assert!(*k == l && (was - is).abs() < 1.0, "{k}: {was} {is}");
    }
    let y = on(&d);
    assert_eq!(kinds(&d.release((x + 3.0, y), 0.0)), ["land"]);
    assert_eq!((keys(&d).as_str(), icons(&d)), (ORDER, before));
}

#[test]
fn a_pinned_app_goes_anywhere_among_the_pinned_and_no_further() {
    // Lifted "a" leaves show-apps b c x …: it goes before b, c or x.
    for (seam_at, order, before) in [
        (2, "show-apps b a c x y sep apps s t trash", Some("c")),
        (3, "show-apps b c a x y sep apps s t trash", None),
        (9, "show-apps b c a x y sep apps s t trash", None),
    ] {
        let mut d = dock(full());
        lift(&mut d, "a");
        let to = (seam(&d, seam_at), on(&d));
        assert!(d.pointer(to, true, 1.0).is_empty());
        let _ = d.frame(1000.0, false);
        assert_eq!(d.gap.total(), 54.0, "one tile's room");
        let effects = d.release(to, 1000.0);
        assert_eq!(kinds(&effects), ["land", "say"]);
        assert_eq!(says(&effects), [arranged("a", before)]);
        assert_eq!(keys(&d), order);
        assert_eq!(d.gap.total(), 0.0, "it fills the room");
    }
    // Leftward, past Show Apps.
    let mut d = dock(full());
    lift(&mut d, "c");
    let to = (seam(&d, 0), on(&d));
    assert_eq!(says(&d.release(to, 0.0)), [arranged("c", Some("a"))]);
    assert_eq!(keys(&d), "show-apps c a b x y sep apps s t trash");
}

#[test]
fn an_app_not_pinned_joins_the_pinned_or_goes_back() {
    let mut d = dock(full());
    lift(&mut d, "y");
    let to = (seam(&d, 2), on(&d));
    assert_eq!(says(&d.release(to, 0.0)), [arranged("y", Some("b"))]);
    assert_eq!(keys(&d), "show-apps a y b c x sep apps s t trash");
    let mut d = dock(full());
    lift(&mut d, "y");
    let end = (seam(&d, 4), on(&d));
    assert_eq!(says(&d.release(end, 0.0)), [arranged("y", None)]);
    // Over the stacks, or off the dock: nothing to remove it from.
    for to in [(seam(&d, 8), on(&d)), (640.0, -200.0)] {
        let mut d = dock(full());
        lift(&mut d, "y");
        d.pointer(to, true, 0.0);
        assert!(!d.carried().unwrap().removes);
        assert_eq!(kinds(&d.release(to, 0.0)), ["land"]);
        assert_eq!(keys(&d), ORDER);
    }
}

#[test]
fn the_first_app_pinned_goes_after_show_apps() {
    let mut d = dock(vec![
        app("show-apps", AppState::Stopped),
        drags("x", Drag::Pin),
        drags("y", Drag::Pin),
        sep("sep"),
        app("trash", AppState::Stopped),
    ]);
    lift(&mut d, "y");
    let to = (seam(&d, 1), on(&d));
    assert_eq!(says(&d.release(to, 0.0)), [arranged("y", None)]);
    assert_eq!(keys(&d), "show-apps y x sep trash");
}

#[test]
fn stacks_move_among_themselves_after_the_applications() {
    let mut d = dock(full());
    lift(&mut d, "t");
    let to = (seam(&d, 0), on(&d));
    assert_eq!(says(&d.release(to, 0.0)), [arranged("t", Some("s"))]);
    assert_eq!(keys(&d), "show-apps a b c x y sep apps t s trash");
    let mut d = dock(full());
    lift(&mut d, "apps");
    let to = (seam(&d, 9), on(&d));
    assert_eq!(kinds(&d.release(to, 0.0)), ["land"], "it has its place");
    assert_eq!(keys(&d), ORDER);
}

#[test]
fn what_can_go_is_removed_well_clear_of_the_dock_in_any_direction() {
    for key in ["b", "s", "apps"] {
        let d = dock(full());
        let above = d.height() - 4.0 - 60.0;
        let (left, right) = (d.left(), d.left() + d.track.length);
        for (near, far) in [
            ((640.0, above - 71.0), (640.0, above - 73.0)),
            ((left - 71.0, on(&d)), (left - 73.0, on(&d))),
            ((right + 71.0, on(&d)), (right + 73.0, on(&d))),
        ] {
            let mut d = dock(full());
            lift(&mut d, key);
            d.pointer(near, true, 0.0);
            assert!(!d.carried().unwrap().removes, "{key} {near:?}");
            d.pointer(far, true, 0.0);
            assert!(d.carried().unwrap().removes, "{key} {far:?}");
            let _ = d.frame(1000.0, false);
            assert_eq!(d.gap.total(), 0.0, "the dock closes up");
            let effects = d.release(far, 1000.0);
            assert_eq!(kinds(&effects), ["land", "say"]);
            assert_eq!(says(&effects), [ProgramMessage::Remove { key: key.into() }]);
            assert!(!keys(&d).split(' ').any(|k| k == key));
        }
    }
}
