//! The page thread on its own: what it skips when newer work is queued
//! behind it, what it keeps to draw again, and what a scale change redraws.
use super::super::pages::{self, Job, KEPT, KEPT_BYTES};
use super::*;
use crate::protocol::{Display, Page, PageKind, View};

/// A page of no items (nothing slow to draw), told apart by its total.
fn page(key: &str, n: usize) -> Page {
    Page {
        key: key.into(),
        title: "T".into(),
        uri: Some(format!("file:///{key}")),
        kind: PageKind::Folder,
        usable: true,
        note: None,
        total: n as u32,
        items: vec![],
    }
}

fn stack(key: &str, n: usize) -> Job {
    Job::Stack {
        view: View::Grid,
        display: Display::Folder,
        page: page(key, n),
    }
}

/// What the page thread makes of `jobs`, all queued before it starts (so
/// that they come to it as one batch): (subfolder, key, total, scale).
fn made(jobs: Vec<Job>) -> Vec<(bool, String, usize, f64)> {
    let (tx, rx) = mpsc::sync_channel(jobs.len());
    jobs.into_iter().for_each(|j| tx.send(j).unwrap());
    drop(tx);
    let (inbox_tx, events) = async_channel::unbounded();
    let thread = std::thread::spawn(move || pages::run(rx, inbox_tx));
    let start = Instant::now();
    while !thread.is_finished() {
        assert!(start.elapsed() < DEADLINE, "the page thread did not end");
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut out = vec![];
    while let Ok(e) = events.try_recv() {
        match e {
            Event::Stack(p) => out.push((false, p.key.clone(), p.total, p.scale)),
            Event::Subfolder(p) => out.push((true, p.key.clone(), p.total, p.scale)),
            other => panic!("{other:?}"),
        }
    }
    out
}

fn m(sub: bool, key: &str, total: usize, scale: f64) -> (bool, String, usize, f64) {
    (sub, key.into(), total, scale)
}

#[test]
fn a_page_queued_behind_a_newer_one_of_its_slot_is_skipped() {
    let got = made(vec![
        stack("a", 1),
        Job::Subfolder(page("a", 10)),
        stack("b", 1),
        stack("a", 2),
        Job::Subfolder(page("a", 11)),
        stack("a", 3),
    ]);
    // A stack and a subfolder of one key are two slots.
    assert_eq!(
        got,
        [
            m(false, "b", 1, 1.0),
            m(true, "a", 11, 1.0),
            m(false, "a", 3, 1.0)
        ]
    );
}

#[test]
fn a_scale_change_redraws_the_latest_kept_pages_only() {
    let got = made(vec![stack("a", 1), Job::Scale(1.0)]);
    assert_eq!(
        got,
        [m(false, "a", 1, 1.0)],
        "the same scale redraws nothing"
    );
    let mut jobs: Vec<Job> = (0..KEPT + 10).map(|i| stack(&format!("k{i}"), i)).collect();
    jobs.push(Job::Scale(2.0));
    let got = made(jobs);
    let again: Vec<_> = got.iter().filter(|p| p.3 == 2.0).collect();
    assert_eq!(again.len(), KEPT, "at most KEPT kept");
    assert_eq!(again.first().map(|p| p.2), Some(10), "the oldest went");
    assert_eq!(again.last().map(|p| p.2), Some(KEPT + 9));
    // A page sent again is kept once, as the latest.
    let got = made(vec![
        stack("a", 1),
        stack("b", 1),
        Job::Scale(2.0),
        stack("a", 5),
    ]);
    let again: Vec<_> = got.iter().filter(|p| p.3 == 2.0).cloned().collect();
    assert_eq!(again, [m(false, "b", 1, 2.0), m(false, "a", 5, 2.0)]);
}

#[test]
fn keep_forgets_the_stacks_the_tiles_no_longer_have() {
    let got = made(vec![
        stack("a", 1),
        stack("b", 1),
        Job::Keep(vec!["a".into(), "b".into()]),
        stack("a", 2),
        Job::Keep(vec!["b".into()]),
        Job::Scale(2.0),
    ]);
    let again: Vec<_> = got.iter().filter(|p| p.3 == 2.0).cloned().collect();
    assert_eq!(again, [m(false, "b", 1, 2.0)]);
}

/// A fan page for `key` of about `bytes` (empty items: the fan draws only
/// its first few, so the page thread makes it fast and holds little of it).
fn weighing(key: &str, n: usize, bytes: usize) -> Job {
    let mut p = page(key, n);
    let item = crate::protocol::Item {
        id: "i".into(),
        label: String::new(),
        icon: String::new(),
        does: crate::protocol::Does::Open,
        fit: false,
    };
    p.items = vec![item; bytes / size_of::<crate::protocol::Item>()];
    p.total = p.total.max(p.items.len() as u32);
    Job::Stack {
        view: View::Fan,
        display: Display::Folder,
        page: p,
    }
}

#[test]
fn the_kept_pages_are_bounded_by_what_they_hold_and_the_latest_kept() {
    let Job::Stack { page: one, .. } = weighing("k", 0, 2 << 20) else {
        unreachable!()
    };
    let fit = KEPT_BYTES / one.bytes();
    assert!(
        fit < KEPT,
        "the bytes bound, not the count, is what is tested"
    );
    let mut jobs: Vec<Job> = (0..fit + 3)
        .map(|i| weighing(&format!("k{i}"), i, 2 << 20))
        .collect();
    jobs.push(Job::Scale(2.0));
    let got = made(jobs);
    let again: Vec<_> = got.iter().filter(|p| p.3 == 2.0).map(|p| &p.1).collect();
    // The latest, and as many before it as fit.
    let kept: Vec<_> = (2..fit + 3).map(|i| format!("k{i}")).collect();
    assert_eq!(again, kept.iter().collect::<Vec<_>>());
    // However much the latest holds, it is kept.
    let got = made(vec![
        stack("a", 1),
        weighing("huge", 1, KEPT_BYTES + 1024),
        Job::Scale(2.0),
    ]);
    let again: Vec<_> = got.iter().filter(|p| p.3 == 2.0).map(|p| &p.1).collect();
    assert_eq!(again, ["a", "huge"]);
}

/// A fan page for `key` that holds exactly `bytes` ([`Page::bytes`]): empty
/// items, the first with an id that makes up the rest.
fn holding(key: &str, bytes: usize) -> Job {
    let mut p = page(key, 0);
    let item = crate::protocol::Item {
        id: String::new(),
        label: String::new(),
        icon: String::new(),
        does: crate::protocol::Does::Open,
        fit: false,
    };
    let (room, each) = (bytes - p.bytes(), size_of::<crate::protocol::Item>());
    p.items = vec![item; room / each];
    p.items[0].id = "i".repeat(room % each);
    p.total = p.items.len() as u32;
    assert_eq!(p.bytes(), bytes);
    Job::Stack {
        view: View::Fan,
        display: Display::Folder,
        page: p,
    }
}

#[test]
fn the_kept_pages_fill_their_bound_to_the_byte_and_not_past_it() {
    // Before the latest, two that hold KEPT_BYTES and `over` more.
    for (over, kept) in [(0, &["o1", "o2", "z"][..]), (1, &["o2", "z"])] {
        let half = KEPT_BYTES / 2;
        let got = made(vec![
            holding("o1", half),
            holding("o2", KEPT_BYTES - half + over),
            stack("z", 1),
            Job::Scale(2.0),
        ]);
        let again: Vec<_> = got.iter().filter(|p| p.3 == 2.0).map(|p| &p.1).collect();
        assert_eq!(again, kept, "{over} byte(s) past the bound");
    }
}

#[test]
fn a_page_weighs_its_text_and_items() {
    let empty = page("k", 0);
    let base = empty.bytes();
    assert!(base >= size_of::<Page>() + "k".len() + "T".len() + "file:///k".len());
    let mut p = empty.clone();
    p.note = Some("n".repeat(100));
    assert_eq!(p.bytes(), base + 100);
    p.items = vec![crate::protocol::Item {
        id: "i".repeat(10),
        label: "l".repeat(20),
        icon: "c".repeat(30),
        does: crate::protocol::Does::Open,
        fit: true,
    }];
    let item = size_of::<crate::protocol::Item>() + 60;
    assert_eq!(p.bytes(), base + 100 + item);
    p.items.push(p.items[0].clone());
    assert_eq!(p.bytes(), base + 100 + 2 * item);
}

#[test]
fn keep_redraws_a_kept_stack_whose_icon_file_changed_on_disk() {
    let dir = std::env::temp_dir().join(format!("efny-dock-page-reload-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let icon_path = dir.join("calc.png");
    let write_png = |path: &std::path::Path, rgba: [u8; 4]| {
        image::RgbaImage::from_pixel(16, 16, image::Rgba(rgba))
            .save(path)
            .unwrap();
    };
    write_png(&icon_path, [255, 0, 0, 255]);

    let mut p = page("stack:applications", 1);
    p.kind = PageKind::Applications;
    p.uri = None;
    p.items = vec![crate::protocol::Item {
        id: "org.escapefromny.Calculator.desktop".into(),
        label: "Calculator".into(),
        icon: icon_path.display().to_string(),
        does: crate::protocol::Does::Open,
        fit: false,
    }];

    let (tx, rx) = mpsc::sync_channel(8);
    let (inbox_tx, events) = async_channel::unbounded();
    let thread = std::thread::spawn(move || pages::run(rx, inbox_tx));
    let next_event = || {
        let start = Instant::now();
        loop {
            if let Ok(ev) = events.try_recv() {
                return ev;
            }
            assert!(start.elapsed() < DEADLINE, "timed out waiting for event");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let bgra = |ev: Event| match ev {
        Event::Stack(page) => {
            let img = &page.items[0].icon.as_ref().unwrap().image;
            crate::art::bytes(img).unwrap().1[..4].to_vec()
        }
        other => panic!("expected Stack, got {other:?}"),
    };

    tx.send(Job::Stack {
        view: View::Grid,
        display: Display::Folder,
        page: p,
    })
    .unwrap();
    assert_eq!(bgra(next_event()), [0, 0, 255, 255]);

    // Unchanged icon file: Keep emits nothing before the Subfolder sentinel.
    tx.send(Job::Keep(vec!["stack:applications".into()]))
        .unwrap();
    tx.send(Job::Subfolder(page("sentinel", 0))).unwrap();
    assert!(matches!(next_event(), Event::Subfolder(_)));

    // Replace icon file at the exact same path, then send Keep.
    let staged = dir.join("calc-new.png");
    write_png(&staged, [0, 0, 255, 255]);
    std::fs::rename(&staged, &icon_path).unwrap();
    tx.send(Job::Keep(vec!["stack:applications".into()]))
        .unwrap();
    assert_eq!(bgra(next_event()), [255, 0, 0, 255]);

    drop(tx);
    thread.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
