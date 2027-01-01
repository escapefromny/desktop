//! The grid's layout, scrolling, folders and Back.
use super::*;

#[test]
fn a_grid_lays_out_hits_steps_and_scrolls() {
    let mut g = GridBody::build(&page(400, false, false), false, TILE, &SCREEN);
    let l = g.layout().clone();
    assert_eq!(g.cells(), 401, "the items and the control");
    assert!(l.content > l.viewport, "it scrolls");
    let first = (l.x + l.cells_left + 5.0, l.y + l.cells_top + 5.0);
    assert_eq!(g.hit(first), Some(Target::Item(0)));
    assert!(g.contains(first) && !g.contains((0.0, 0.0)));
    assert_eq!(g.step(None, "down"), Some(Target::Item(0)));
    assert_eq!(g.step(Some(Target::Item(0)), "left"), None);
    assert_eq!(
        g.step(Some(Target::Item(0)), "up"),
        None,
        "no Back at the top level"
    );
    let above_last = 400 - l.columns;
    assert_eq!(
        g.step(Some(Target::Item(above_last)), "down"),
        Some(Target::Item(400))
    );
    assert!(g.scrolled() > 0.0, "scrolled to show it");
    g.scroll(1e9);
    assert_eq!(g.scrolled(), 0.0);
    g.scroll(-1e9);
    assert_eq!(g.scrolled(), l.scroll_max());
    g.scroll(f64::NAN);
    assert_eq!(g.scrolled(), l.scroll_max());
    assert!(g.ops(0.001, None, &Glass::default()).is_empty());
    assert!(
        matches!(
            g.ops(1.0, Some(Target::Item(3)), &Glass::default()).last(),
            Some(Op::Box(..))
        ),
        "the scroll bar"
    );
}

#[test]
fn a_grid_of_nothing_lays_out_without_failing() {
    let mut p = (*page(0, false, false)).clone();
    p.usable = false;
    p.total = 0;
    for note in [None, Some("Cannot read")] {
        p.note = note.map(Into::into);
        for tile in [TILE, (0.0, 0.0), (-1e6, 1e6)] {
            let mut g = GridBody::build(&p, true, tile, &SCREEN);
            assert_eq!(g.cells(), 0);
            assert_eq!(g.step(None, "down"), None);
            let _ = g.ops(1.0, Some(Target::Back), &Glass::default());
        }
    }
}

#[test]
fn an_outline_insets_its_pointer_in_parallel() {
    let o = Outline {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
        radius: 6.0,
        tip: (50.0, 13.0, 11.5),
    };
    let i = o.inset(1.0);
    assert_eq!((i.x, i.width, i.radius), (1.0, 98.0, 5.0));
    assert!(i.tip.1 < 13.0 && i.tip.2 < 11.5 && i.tip.1 > 10.0);
    let flat = Outline {
        tip: (0.0, 0.0, 0.0),
        ..o
    }
    .inset(100.0);
    assert_eq!(
        (flat.width, flat.radius, flat.tip),
        (0.0, 0.0, (0.0, 0.0, 0.0))
    );
}

#[test]
fn a_grid_goes_into_folders_and_back() {
    let mut v = view(page(3, false, false));
    let acts = v.activate(Target::Item(1), 0.0);
    let enter = ProgramMessage::EnterFolder {
        key: "stack:/d".into(),
        uri: "file:///d/1".into(),
        title: "item 1".into(),
    };
    assert_eq!(says(&acts), [enter]);
    let Some(Act::Build {
        ticket,
        page,
        back: true,
    }) = acts.last()
    else {
        panic!("{acts:?}")
    };
    assert_eq!(page.note.as_deref(), Some("Loading…"));
    assert!(
        v.activate(Target::Item(0), 0.0).is_empty(),
        "nothing while it is built"
    );
    let old = *ticket;
    let inner = |uri: &str| {
        let mut p = (*page_inner()).clone();
        p.uri = Some(uri.into());
        Arc::new(p)
    };
    assert!(
        v.arrived(inner("file:///elsewhere")).is_empty(),
        "another folder"
    );
    let acts = v.arrived(inner("file:///d/1"));
    let Some(Act::Build {
        ticket: newer,
        page,
        ..
    }) = acts.first()
    else {
        panic!()
    };
    assert_eq!(page.items.len(), 2);
    v.show(old, GridBody::build(&page_inner(), true, TILE, &SCREEN));
    assert!(
        v.activate(Target::Item(0), 0.0).is_empty(),
        "a stale body does not count"
    );
    let newer = *newer;
    v.show(newer, GridBody::build(page, true, TILE, &SCREEN));
    let back = v.activate(Target::Back, 0.0);
    let Some(Act::Build {
        page, back: false, ..
    }) = back.first()
    else {
        panic!("{back:?}")
    };
    assert_eq!(page.uri.as_deref(), Some("file:///d"));
    assert!(
        view(page_inner()).activate(Target::Back, 0.0).is_empty(),
        "no Back at the top"
    );
}

#[test]
fn a_grid_hits_only_what_its_viewport_shows() {
    let g = GridBody::build(&page(400, false, false), false, TILE, &SCREEN);
    let l = g.layout().clone();
    assert!(
        l.content > l.viewport + 2.0 * grid::PITCH,
        "items hide below"
    );
    let x = l.x + l.cells_left + 5.0;
    let last_seen = l.y + l.cells_top + l.viewport - 1.0;
    assert!(matches!(g.hit((x, last_seen)), Some(Target::Item(_))));
    let below = l.y + l.cells_top + l.viewport + 1.0;
    assert_eq!(g.hit((x, below)), None, "hidden below the viewport");
    let right = l.x + l.cells_left + l.columns as f64 * grid::PITCH + 1.0;
    assert_eq!(g.hit((right, l.y + l.cells_top + 5.0)), None);
}

#[test]
fn down_from_above_a_short_last_row_goes_to_its_last_cell() {
    let mut g = GridBody::build(&page(10, false, false), false, TILE, &SCREEN);
    let (n, c) = (g.cells(), g.layout().columns);
    assert!(c >= 2 && n % c != 0, "{n} cells in {c} columns");
    // The last column of the row above the short last row.
    let from = n - n % c - 1;
    assert!(from % c >= n % c, "nothing below it");
    assert_eq!(
        g.step(Some(Target::Item(from)), "down"),
        Some(Target::Item(n - 1))
    );
    assert_eq!(g.step(Some(Target::Item(n - 1)), "down"), None);
}

#[test]
fn a_folder_that_arrives_counts_only_inside_an_open_grid() {
    let inner = || {
        let mut p = (*page_inner()).clone();
        p.uri = Some("file:///d".into());
        Arc::new(p)
    };
    // The top level asked for nothing, though key and folder match.
    let mut v = view(page(3, false, false));
    assert!(v.arrived(inner()).is_empty(), "not inside a folder");
    let mut v = view(page(3, false, false));
    let acts = v.activate(Target::Item(1), 0.0);
    let folder = || {
        let mut p = (*page_inner()).clone();
        p.uri = Some("file:///d/1".into());
        Arc::new(p)
    };
    assert!(!acts.is_empty());
    v.close(0.0);
    assert!(v.arrived(folder()).is_empty(), "closing: too late");
}

#[test]
fn words_are_in_the_looks_colour_and_the_page_keeps_them_white() {
    let p = page(3, false, false);
    let light = Glass {
        text: gpui::rgb(0x10_2030),
        ..Glass::default()
    };
    let g = GridBody::build(&p, false, TILE, &SCREEN).inked(&light);
    let inks = |ops: &[Op]| {
        let mut seen = std::collections::HashSet::new();
        for op in ops {
            if let Op::Image(_, i) = op {
                let pixels = i.as_bytes(0).unwrap().as_chunks::<4>().0.iter();
                seen.extend(pixels.filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]));
            }
        }
        seen
    };
    let title = &g.ops(1.0, None, &light)[3..4];
    assert_eq!(inks(title), [[0x30, 0x20, 0x10]].into(), "as BGR");
    let kept = p.items[0].label.bitmap.as_ref().unwrap();
    let white = |p: &[u8; 4]| p[3] == 0 || p[..3] == [255; 3];
    assert!(kept.as_bytes(0).unwrap().as_chunks().0.iter().all(white));
}
