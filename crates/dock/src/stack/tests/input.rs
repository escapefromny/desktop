//! Presses and keys on an open view.
use super::*;

#[test]
fn presses_outside_close_presses_inside_activate_on_release() {
    let mut v = view(page(3, false, false));
    let Body::Grid(g) = v.body() else { panic!() };
    let l = g.layout().clone();
    let cell = (l.x + l.cells_left + 5.0, l.y + l.cells_top + 5.0);
    let panel = (l.x + 2.0, l.y + 2.0);
    assert!(
        v.press(panel, true, 0.0).is_empty(),
        "the panel itself does not close it"
    );
    assert!(v.release(panel, 0.0).is_empty());
    assert!(
        v.press(cell, false, 0.0).is_empty(),
        "a right press on an item"
    );
    assert!(v.release(cell, 0.0).is_empty());
    v.press(cell, true, 0.0);
    assert!(v.release((0.0, 0.0), 0.0).is_empty(), "released elsewhere");
    v.press(cell, true, 0.0);
    assert_eq!(says(&v.release(cell, 0.0)).len(), 1);
    let mut v = view(page(3, false, false));
    assert_eq!(v.press((5.0, 5.0), true, 0.0), [Act::Closing]);
    assert!(!v.moved(cell), "nothing is hot once it closes");
}

#[test]
fn keys_move_activate_and_close() {
    let mut v = view(page(5, true, false));
    assert!(v.key("enter", 0.0).is_empty());
    v.key("up", 0.0);
    assert_eq!(v.hot, Some(Target::Item(0)));
    v.key("down", 0.0);
    assert_eq!(v.hot, Some(Target::Item(0)), "stays where it was");
    v.key("x", 0.0);
    assert_eq!(says(&v.key("space", 0.0)).len(), 1);
    let mut v = view(page(5, false, false));
    v.key("right", 0.0);
    assert_eq!(v.hot, Some(Target::Item(0)));
    v.scroll(10.0, (0.0, 0.0));
    assert_eq!(v.hot, None);
    assert_eq!(v.key("escape", 0.0), [Act::Closing]);
}

#[test]
fn a_fan_note_cannot_be_pressed_and_its_rows_can() {
    let mut p = (*page(3, true, false)).clone();
    p.note = Some("Loading…".into());
    let f = FanBody::build(&p, TILE, &SCREEN);
    let kinds: Vec<Slot> = f.rows().map(|(s, _)| s).collect();
    assert_eq!(
        kinds,
        [
            Slot::Item,
            Slot::Item,
            Slot::Item,
            Slot::Note,
            Slot::Control
        ]
    );
    // A little way into each row's label, along the row.
    let on_label = |i: usize| {
        let (dx, dy, angle) = fan::slot(i, 1.0);
        let (sin, cos) = angle.to_radians().sin_cos();
        (TILE.0 + dx - 5.0 * cos, TILE.1 + dy - 5.0 * sin)
    };
    assert_eq!(f.hit(on_label(0)), Some(0));
    assert_eq!(f.hit(on_label(3)), None, "the note");
    assert_eq!(f.hit(on_label(4)), Some(4), "the control");
}

#[test]
fn a_fan_activates_only_the_items_it_shows() {
    let p = page(40, true, false);
    let mut v = view(p.clone());
    let Body::Fan(f) = v.body() else { panic!() };
    let shown = f.items();
    assert!(shown < p.items.len(), "{shown} of {}", p.items.len());
    // Past the items shown is the control, not the item of that index.
    let folder = ProgramMessage::ShowFolder {
        uri: "file:///d".into(),
    };
    assert_eq!(says(&v.activate(Target::Item(shown), 0.0)), [folder]);
    let mut v = view(p);
    let last = v.activate(Target::Item(shown - 1), 0.0);
    assert!(
        !says(&last)
            .iter()
            .any(|m| matches!(m, ProgramMessage::ShowFolder { uri } if uri == "file:///d")),
        "{last:?}"
    );
}

#[test]
fn a_broken_link_is_logged_with_its_id_cut() {
    let mut p = (*page(3, true, false)).clone();
    p.items[2].id = format!("file:///{}", "b".repeat(1 << 20));
    let mut v = view(Arc::new(p));
    let out = crate::log::sink::logged(|| {
        assert_eq!(v.activate(Target::Item(2), 0.0), [Act::Closing]);
    });
    assert_eq!(out.lines().count(), 1, "{out:.300}");
    assert!(out.contains("\"file:///bb") && out.contains("is a broken link"));
    assert!(out.len() <= 2 * crate::log::SHOWN, "{} bytes", out.len());
}
