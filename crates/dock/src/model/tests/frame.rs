//! What a frame draws.
use super::*;

#[test]
fn a_frame_draws_dots_separators_and_the_hovered_name() {
    let mut d = dock(vec![
        app("a", AppState::Running),
        sep("s"),
        app("b", AppState::Stopped),
    ]);
    let f = d.frame(0.0, false);
    assert_eq!(
        (
            f.dots.len(),
            f.separators.len(),
            f.label.is_none(),
            f.moving
        ),
        (1, 1, true, false)
    );
    let rest = f.region;
    d.hear(config(88, false, true), 0.0);
    assert!(d.frame(0.0, false).dots.is_empty(), "no indicators");
    d.follow(at(&d, 0), 0.0);
    let f = d.frame(40.0, false);
    assert!(f.moving && f.label.as_ref().is_some_and(|l| l.0 == "a"));
    assert!(
        f64::from(f.region.size.height) > f64::from(rest.size.height),
        "clicks reach the grown icons"
    );
    assert!(
        d.frame(200.0, true).label.is_none(),
        "not while a menu or view is open"
    );
    d.follow(at(&d, 1), 0.0);
    assert!(
        d.frame(300.0, false).label.is_none(),
        "a separator has no name"
    );
    d.leave(300.0);
    assert!(!d.frame(1000.0, false).moving);
}

#[test]
fn an_empty_dock_draws_its_background_only() {
    let mut d = dock(vec![]);
    let f = d.frame(0.0, false);
    assert!(f.icons.is_empty() && f.back.is_some() && f.label.is_none());
    d.follow(640.0, 0.0);
    assert!(
        click(&mut d, 640.0, Popup::None).is_empty()
            && d.right_press(640.0, Popup::None).is_empty()
    );
}

#[test]
fn labels_are_one_line_and_bounded() {
    assert_eq!(label_text("a\nb\tc"), "a b c");
    let long = label_text(&"é".repeat(10_000));
    assert_eq!(long.chars().count(), 121);
    assert_eq!(label_text(""), "");
}

#[test]
fn a_huge_tile_list_is_cut_and_pictures_are_shared() {
    let tiles: Vec<_> = (0..tile::MAX_TILES + 50)
        .map(|i| crate::protocol::Tile::Separator {
            key: format!("s{i}"),
        })
        .collect();
    let made = tile::prepare(&tiles, 1.0, &mut Pictures::default());
    assert_eq!(made.len(), tile::MAX_TILES);
    let mut d = dock(made);
    let _ = d.frame(0.0, false);
}

#[test]
fn pictures_keep_no_path_longer_than_any_path() {
    use crate::art::icons::MAX_PATH;
    use crate::protocol::{AppState, Face, Layer, Tile as Sent};
    let app = |icon: String| Sent::App {
        drag: Drag::None,
        key: "a".into(),
        name: "A".into(),
        icon,
        state: AppState::Stopped,
        normalize: false,
        files: false,
    };
    let pile = |icon: String| Sent::Stack {
        drag: Drag::None,
        key: "s".into(),
        name: "S".into(),
        face: Face::Pile {
            layers: vec![Layer {
                icon,
                x: 0.0,
                y: 0.0,
                size: 100.0,
                rotation: 0.0,
            }],
            dimmed: false,
        },
    };
    let mut pictures = Pictures::default();
    // Missing files of a length a path may have: kept, so not looked at
    // again.
    let short = |i: usize| format!("/nonexistent/{i:0>w$}", w = MAX_PATH - 13);
    assert_eq!(short(0).len(), MAX_PATH);
    tile::prepare(&[app(short(1)), pile(short(2))], 1.0, &mut pictures);
    assert_eq!(pictures.kept(), (1, 1));
    // A host's megabyte "paths": none kept, however many.
    for i in 0..20 {
        let long = format!("/{}{i}", "x".repeat(1 << 20));
        let made = tile::prepare(&[app(long.clone()), pile(long)], 1.0, &mut pictures);
        assert!(made[0].icon.is_none());
    }
    assert_eq!(pictures.kept(), (1, 1));
}

#[test]
fn a_gap_moves_the_tiles_apart_about_the_middle() {
    let mut d = dock(vec![sep("a"), sep("b"), sep("c")]);
    let xs = |d: &mut Dock, now| -> Vec<f64> {
        let f = d.frame(now, false);
        f.separators.iter().map(|b| f64::from(b.origin.x)).collect()
    };
    let rest = xs(&mut d, 0.0);
    d.hear(Event::Host(HostMessage::Gap(Some(1))), 0.0);
    let open = xs(&mut d, 1000.0);
    let half = crate::geometry::gap::WIDTH / 2.0;
    let moved: Vec<f64> = open.iter().zip(&rest).map(|(o, r)| o - r).collect();
    assert_eq!(moved.len(), 3);
    for (m, want) in moved.iter().zip([-half, half, half]) {
        assert!((m - want).abs() < 1e-3, "{moved:?}");
    }
}

#[test]
fn a_stack_face_is_made_again_at_a_new_scale() {
    use crate::art::bytes;
    use crate::art::icons::pixels;
    use crate::geometry::magnify::TEXTURE;
    use crate::protocol::{Face, Tile as Sent};
    let tiles = [Sent::Stack {
        drag: Drag::None,
        key: "s".into(),
        name: "S".into(),
        face: Face::Pile {
            layers: vec![],
            dimmed: false,
        },
    }];
    let mut pictures = Pictures::default();
    for scale in [1.0, 2.0, 1.0] {
        let made = tile::prepare(&tiles, scale, &mut pictures);
        let icon = made[0].icon.as_ref().unwrap();
        assert_eq!(bytes(&icon.image).unwrap().0, pixels(TEXTURE, scale));
    }
}

#[test]
fn a_pile_far_over_the_layer_bound_is_kept_as_what_is_drawn() {
    use crate::art::face::MAX_LAYERS;
    use crate::protocol::{Face, Layer, Tile as Sent};
    let layer = |icon: String| Layer {
        icon,
        x: 0.0,
        y: 0.0,
        size: 1000.0,
        rotation: 0.0,
    };
    // `behind` layers named `back`, then MAX_LAYERS named `front`: its whole
    // description is megabytes, far over what the face cache keeps; what is
    // drawn of it is MAX_LAYERS layers of short paths.
    let stack = |behind: usize, back: &str, front: &str| Sent::Stack {
        drag: Drag::None,
        key: "s".into(),
        name: "S".into(),
        face: Face::Pile {
            layers: (0..behind)
                .map(|i| layer(format!("/nonexistent/{back}{i}.png")))
                .chain((0..MAX_LAYERS).map(|i| layer(format!("/nonexistent/{front}{i}.png"))))
                .collect(),
            dimmed: false,
        },
    };
    let mut pictures = Pictures::default();
    for _ in 0..3 {
        let made = tile::prepare(&[stack(50_000, "a", "f")], 1.0, &mut pictures);
        assert!(made[0].icon.is_some());
    }
    assert_eq!(pictures.kept(), (0, 1), "one face, kept");
    // Different only behind what is drawn: the same face.
    let _ = tile::prepare(&[stack(60_000, "b", "f")], 1.0, &mut pictures);
    let _ = tile::prepare(&[stack(0, "c", "f")], 1.0, &mut pictures);
    assert_eq!(pictures.kept(), (0, 1), "the same front, the same face");
    let _ = tile::prepare(&[stack(50_000, "a", "g")], 1.0, &mut pictures);
    assert_eq!(pictures.kept(), (0, 2), "another front, another face");
}

#[test]
fn changing_icon_size_rebuilds_track_scales_band_and_resizes_when_taller() {
    let mut d = dock(vec![
        app("a", AppState::Running),
        sep("s"),
        app("b", AppState::Stopped),
    ]);
    let before = d.frame(0.0, false);
    assert_eq!(f64::from(before.back.unwrap().size.height), 60.0);
    let len_48 = d.track.length;

    // Larger resting size still under magnification (88): track widens, band thickens, window height stays the same.
    let effects = d.hear(config_with_size(64, 88, true, true), 0.0);
    assert!(kinds(&effects).is_empty());
    assert!(d.track.length > len_48);
    let f64_frame = d.frame(0.0, false);
    assert_eq!(f64::from(f64_frame.back.unwrap().size.height), 76.0);
    assert_eq!(f64::from(f64_frame.separators[0].size.height), 48.0);

    // Resting size above magnification (0 = off): window resizes to fit the taller icons.
    let effects = d.hear(config_with_size(96, 0, true, true), 0.0);
    assert_eq!(kinds(&effects), ["resize"]);
    let f96 = d.frame(0.0, false);
    assert_eq!(f64::from(f96.back.unwrap().size.height), 108.0);
    assert_eq!(d.magnified(), 96.0);
    assert_eq!(d.max_scale(), 1.0);
}
