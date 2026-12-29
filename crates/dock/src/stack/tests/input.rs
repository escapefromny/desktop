//! Presses and keys on an open view.
use super::*;
use crate::art::Picture;
use crate::stack::view::Dragged;

fn icon_of(v: &View, item: usize, side: f64) -> Option<(Picture, f64)> {
    let icon = v.page().items[item].icon.as_ref().expect("an icon");
    Some((icon.image.clone(), side))
}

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

#[test]
fn file_uris_decode_to_local_paths_and_bad_ones_are_refused() {
    use crate::stack::view::input::uri_path;
    use std::path::PathBuf;

    assert_eq!(uri_path("file:///"), Some(PathBuf::from("/")));
    assert_eq!(
        uri_path("file:///home/tester/Downloads/report.pdf"),
        Some(PathBuf::from("/home/tester/Downloads/report.pdf"))
    );
    assert_eq!(
        uri_path("file://localhost/tmp/My%20File%20%231%20%E2%9C%93.txt"),
        Some(PathBuf::from("/tmp/My File #1 ✓.txt"))
    );
    for bad in [
        "",
        "org.escapefromny.Calculator.desktop",
        "https://example.com/a.pdf",
        "smb://nas/share/a.pdf",
        "file://otherhost/tmp/a.pdf",
        "file://relative/a.pdf",
        "file:///a%2",
        "file:///a%ZZb",
        "file:///a%00b",
        "file:///a%FFb",
    ] {
        assert_eq!(uri_path(bad), None, "{bad}");
    }
}

#[test]
fn dragging_a_file_or_folder_out_of_a_stack_starts_a_drag_and_closes_without_opening() {
    use crate::stack::view::input::DRAG_DISTANCE;
    use std::path::PathBuf;

    // Grid: small wiggle (< DRAG_DISTANCE) stays a click and opens on release.
    let mut v = view(page(3, false, false));
    let Body::Grid(g) = v.body() else { panic!() };
    let l = g.layout().clone();
    let cell0 = (l.x + l.cells_left + 10.0, l.y + l.cells_top + 10.0);
    let cell1 = (
        l.x + l.cells_left + grid::PITCH + 10.0,
        l.y + l.cells_top + 10.0,
    );
    v.press(cell0, true, 0.0);
    assert!(
        v.drag((cell0.0 + DRAG_DISTANCE - 0.5, cell0.1), true, 10.0)
            .is_empty()
    );
    assert_eq!(says(&v.release((cell0.0 + 2.0, cell0.1), 20.0)).len(), 1);

    // Grid: dragging a file past DRAG_DISTANCE emits Drag(directory: false) + Closing,
    // and releasing afterwards does not open the file.
    let mut v = view(page(3, false, false));
    v.press(cell0, true, 0.0);
    let acts = v.drag((cell0.0 + DRAG_DISTANCE + 1.0, cell0.1), true, 15.0);
    assert_eq!(
        acts,
        [
            Act::Drag(Dragged {
                path: PathBuf::from("/d/0"),
                directory: false,
                icon: icon_of(&v, 0, grid::ICON),
            }),
            Act::Closing,
        ]
    );
    assert!(v.closing());
    assert!(v.release(cell0, 30.0).is_empty(), "consumed by drag");

    // Grid: dragging a subfolder emits Drag(directory: true) instead of entering it.
    let mut v = view(page(3, false, false));
    v.press(cell1, true, 0.0);
    let acts = v.drag((cell1.0, cell1.1 - DRAG_DISTANCE - 1.0), true, 15.0);
    assert_eq!(
        acts,
        [
            Act::Drag(Dragged {
                path: PathBuf::from("/d/1"),
                directory: true,
                icon: icon_of(&v, 1, grid::ICON),
            }),
            Act::Closing,
        ]
    );

    // Fan: dragging row 0 out of the Downloads fan works identically.
    let mut v = view(page(3, true, false));
    let r0 = row(0);
    v.press(r0, true, 0.0);
    let acts = v.drag((r0.0 - DRAG_DISTANCE - 2.0, r0.1), true, 25.0);
    assert_eq!(
        acts,
        [
            Act::Drag(Dragged {
                path: PathBuf::from("/d/0"),
                directory: false,
                icon: icon_of(&v, 0, fan::ICON),
            }),
            Act::Closing,
        ]
    );
}

#[test]
fn non_file_targets_and_released_buttons_never_start_a_drag() {
    use crate::stack::view::input::DRAG_DISTANCE;

    // Broken symlink (item 2: Does::Nothing) and control row (row 3: Open in Files) in Fan.
    for idx in [2, 3] {
        let mut v = view(page(3, true, false));
        let p = row(idx);
        v.press(p, true, 0.0);
        assert!(
            v.drag((p.0 + DRAG_DISTANCE + 5.0, p.1), true, 10.0)
                .is_empty()
        );
    }

    // Applications stack: never draggable.
    let mut v = view(page(3, true, true));
    let r0 = row(0);
    v.press(r0, true, 0.0);
    assert!(
        v.drag((r0.0 + DRAG_DISTANCE + 5.0, r0.1), true, 10.0)
            .is_empty()
    );

    // Moving without left button held clears the press.
    let mut v = view(page(3, true, false));
    v.press(r0, true, 0.0);
    assert!(
        v.drag((r0.0 + DRAG_DISTANCE + 5.0, r0.1), false, 10.0)
            .is_empty()
    );
    assert!(v.release(r0, 20.0).is_empty());

    // Back button in a subfolder grid is not draggable.
    let p = page(2, false, false);
    let g = GridBody::build(&p, true, TILE, &SCREEN);
    let l = g.layout().clone();
    let back_pt = (l.x + grid::PAD_SIDE + 2.0, l.y + 18.0);
    let mut v = View::new(p, Body::Grid(g), SCREEN, TILE, [0.0; 4]);
    v.start(0.0);
    assert_eq!(v.hit(back_pt), Some(Target::Back));
    v.press(back_pt, true, 0.0);
    assert!(
        v.drag((back_pt.0 + DRAG_DISTANCE + 5.0, back_pt.1), true, 10.0)
            .is_empty()
    );

    // Presses and drags while building or closing do nothing.
    let mut v = view(page(3, false, false));
    let _ = v.activate(Target::Item(1), 0.0); // now building subfolder
    let Body::Grid(g) = v.body() else { panic!() };
    let l = g.layout().clone();
    let cell0 = (l.x + l.cells_left + 10.0, l.y + l.cells_top + 10.0);
    v.press(cell0, true, 0.0);
    assert!(
        v.drag((cell0.0 + DRAG_DISTANCE + 5.0, cell0.1), true, 10.0)
            .is_empty()
    );
    v.close(20.0);
    assert!(v.press(cell0, true, 25.0).is_empty());
}
