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
    let mut c: Cache<u32, u32> = Cache::new(2);
    assert_eq!(c.get_or(1, || 10), 10);
    assert_eq!(c.get_or(2, || 20), 20);
    assert_eq!(c.get_or(1, || 99), 10, "kept");
    assert_eq!(c.get_or(3, || 30), 30);
    assert_eq!(c.len(), 2);
    assert_eq!(c.get_or(2, || 21), 21, "2 was the oldest, so it went");
    assert!(!c.is_empty());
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
