//! Stack faces, turned icons, bounded sizes and the cache.
use super::*;

#[test]
fn sizes_are_bounded() {
    assert_eq!(icons::pixels(48.0, 2.0), 96);
    assert_eq!(icons::pixels(48.0, 0.0), 1);
    assert_eq!(icons::pixels(f64::NAN, 1.0), icons::MAX_PX);
    assert_eq!(icons::pixels(1e300, 1e300), icons::MAX_PX);
}

#[test]
fn a_cache_forgets_what_it_used_longest_ago() {
    let mut c: Cache<u32, u32> = Cache::new(2, 0, |_| 0);
    assert_eq!(c.get_or(1, || 10), 10);
    assert_eq!(c.get_or(2, || 20), 20);
    assert_eq!(c.get_or(1, || 99), 10, "kept");
    // Refreshing an existing key in a full cache replaces it in place without
    // evicting the other entry.
    assert_eq!(c.get_if(2, |v| *v == 999, || 22), 22);
    assert_eq!(c.get_or(1, || 99), 10, "1 was not evicted");
    assert_eq!(c.get_or(3, || 30), 30);
    assert_eq!(c.len(), 2);
    assert_eq!(c.get_or(2, || 21), 21, "2 was the oldest, so it went");
    assert!(!c.is_empty());
}

#[test]
fn a_cache_keeps_only_so_much_that_nothing_else_holds() {
    use std::sync::Arc;
    type Value = Arc<Vec<u8>>;
    let alone = |v: &Value| {
        if Arc::strong_count(v) == 1 {
            v.len()
        } else {
            0
        }
    };
    let mut c: Cache<u32, Value> = Cache::new(100, 25, alone);
    let ten = || Arc::new(vec![0; 10]);
    // All shown, as a page's are while it is made: none goes, so making it
    // again reads nothing.
    let shown: Vec<Value> = (0..10).map(|i| c.get_or(i, ten)).collect();
    assert_eq!((c.len(), c.spare()), (10, 0));
    for (i, v) in shown.iter().enumerate() {
        let again = c.get_or(i as u32, || panic!("{i} was forgotten"));
        assert!(Arc::ptr_eq(&again, v));
    }
    // Shown no more: the next new one makes room, longest unused first.
    let still = shown[0].clone();
    drop(shown);
    assert_eq!(c.spare(), 90);
    drop(c.get_or(10, ten));
    assert_eq!((c.len(), c.spare()), (4, 30), "0 is shown, 10 is new");
    let kept = |c: &mut Cache<u32, Value>, k| {
        let mut made = false;
        let v = c.get_if(
            k,
            |_| true,
            || {
                made = true;
                Arc::new(vec![])
            },
        );
        drop(v);
        !made
    };
    assert!(kept(&mut c, 0) && kept(&mut c, 8) && kept(&mut c, 9) && kept(&mut c, 10));
    assert!(!kept(&mut c, 1));
    drop(still);
    // One larger than the room is kept while it is shown.
    let big = c.get_or(20, || Arc::new(vec![0; 1000]));
    assert!(Arc::ptr_eq(&big, &c.get_or(20, ten)));
}

#[test]
fn icons_no_longer_shown_are_forgotten_by_size() {
    let s = Scratch::new("spare");
    let mut c = icons::cache();
    let px = icons::MAX_PX;
    let each = (px * px * 4) as usize;
    let room = icons::SPARE / each;
    // An SVG, as it is drawn that large faster than a PNG is resized.
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>"#;
    for i in 0..room + 2 {
        let path = s.file(&format!("{i}.svg"), svg);
        assert!(icons::cached(&mut c, &path, px, false).is_some());
    }
    assert!(c.spare() <= icons::SPARE + each, "{}", c.spare());
    assert!(c.len() <= room + 1, "{}", c.len());
}

fn layer(icon: &str, size: f64) -> Layer {
    Layer {
        icon: icon.into(),
        x: 100.0,
        y: 100.0,
        size,
        rotation: 5.0,
    }
}

#[test]
fn stack_faces_draw_with_what_is_there() {
    let s = Scratch::new("face");
    let full = s.png("full.png", &square(16, 0, 16));
    let missing = Face::Icon {
        icon: "/nonexistent.png".into(),
        glyph: None,
        dimmed: false,
    };
    assert_eq!(
        bytes(&stack_face(&missing, 32).unwrap().image).unwrap().0,
        32
    );
    let glyph = Face::Icon {
        icon: full.clone(),
        glyph: Some(layer(&full, 300.0)),
        dimmed: false,
    };
    let (_, b) = bytes(&stack_face(&glyph, 40).unwrap().image)
        .map(|(s, b)| (s, b.to_vec()))
        .unwrap();
    let centre = ((20 * 40 + 20) * 4) as usize;
    assert!(b[centre] < 200, "the glyph darkens the folder");
    let pile = Face::Pile {
        layers: vec![layer(&full, 1e300), layer(&full, 0.0), layer("", 500.0)],
        dimmed: true,
    };
    let face = stack_face(&pile, 32).unwrap();
    assert!(alpha_at(&face.image, 16, 16) <= 115, "dimmed to 45 %");
    let none = Face::Pile {
        layers: vec![],
        dimmed: false,
    };
    assert_eq!(alpha_at(&stack_face(&none, 8).unwrap().image, 4, 4), 0);
    assert!(stack_face(&none, 0).is_none());
}

#[test]
fn turning_goes_clockwise_and_refuses_what_it_cannot_turn() {
    // White with a red mark in the middle of the top edge.
    let src = picture(RgbaImage::from_fn(20, 20, |x, y| {
        if y < 6 && (7..13).contains(&x) {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([255; 4])
        }
    }));
    let at = |p: &crate::art::Picture, x: u32, y: u32| {
        let (side, b) = bytes(p).unwrap();
        let i = ((y * side + x) * 4) as usize;
        b[i..i + 4].to_vec()
    };
    let q = turned(&src, 20.0, 90.0).unwrap();
    let n = bytes(&q).unwrap().0;
    // BGRA: red is [0, 0, 255, 255].
    assert_eq!(
        at(&q, n - 4, n / 2),
        [0, 0, 255, 255],
        "the top goes to the right"
    );
    assert_eq!(at(&q, 4, n / 2), [255; 4]);
    let still = turned(&src, 20.0, 0.0).unwrap();
    assert_eq!(
        (
            bytes(&still).unwrap().0,
            at(&still, 11, 3),
            at(&still, 0, 0)[3]
        ),
        (22, vec![0, 0, 255, 255], 0)
    );
    assert!(turned(&src, 0.0, 10.0).is_none());
    assert!(turned(&src, 1e9, 10.0).is_none());
    assert!(turned(&src, 20.0, f64::NAN).is_none());
    assert!(turned(&picture(RgbaImage::new(4, 2)), 20.0, 10.0).is_none());
    assert!(turned(&picture(RgbaImage::new(0, 0)), 20.0, 10.0).is_none());
}

#[test]
fn a_cached_icon_reloads_when_its_file_changes_or_appears() {
    let s = Scratch::new("cached-reload");
    let target = s.0.join("calc.png");
    let path = target.display().to_string();
    let mut c = icons::cache();
    let bgra = |icon: &icons::Icon| {
        let (_, b) = bytes(&icon.image).unwrap();
        b[..4].to_vec()
    };

    assert!(icons::cached(&mut c, &path, 16, false).is_none());
    assert_eq!(c.len(), 1);

    // Appears on disk: red ([0, 0, 255, 255] in BGRA).
    RgbaImage::from_pixel(16, 16, Rgba([255, 0, 0, 255]))
        .save(&target)
        .unwrap();
    let first = icons::cached(&mut c, &path, 16, false).expect("loaded once created");
    assert_eq!(bgra(&first), [0, 0, 255, 255]);
    assert_eq!(c.len(), 1, "replaced in place");

    // Replaced by atomic rename (new inode, same path, same dimensions): blue.
    let staged = s.0.join("calc-new.png");
    RgbaImage::from_pixel(16, 16, Rgba([0, 0, 255, 255]))
        .save(&staged)
        .unwrap();
    std::fs::rename(&staged, &target).unwrap();
    let second = icons::cached(&mut c, &path, 16, false).expect("reloaded after rename");
    assert_eq!(bgra(&second), [255, 0, 0, 255]);
    assert_eq!(c.len(), 1);

    // Rewritten in place (same inode, different size/mtime): green.
    RgbaImage::from_pixel(32, 32, Rgba([0, 255, 0, 255]))
        .save(&target)
        .unwrap();
    let third = icons::cached(&mut c, &path, 16, false).expect("reloaded after overwrite");
    assert_eq!(bgra(&third), [0, 255, 0, 255]);
    assert_eq!(c.len(), 1);

    // Removed again, and non-regular/invalid paths have no stamp.
    std::fs::remove_file(&target).unwrap();
    assert!(icons::cached(&mut c, &path, 16, false).is_none());
    assert_eq!(c.len(), 1);
    assert!(icons::stamp("").is_none());
    assert!(icons::stamp("relative/calc.png").is_none());
    assert!(icons::stamp(&format!("/{}", "a".repeat(icons::MAX_PATH))).is_none());
    assert!(icons::stamp(s.0.to_str().unwrap()).is_none());
}
