//! A stack's pile: at most its last `MAX_LAYERS` layers are drawn, however
//! many the host sends.
use super::*;
use crate::art::face::{MAX_LAYERS, drawn};
use crate::log::sink::logged;

/// A layer over the whole tile.
fn whole(icon: &str) -> Layer {
    Layer {
        icon: icon.into(),
        x: 0.0,
        y: 0.0,
        size: 1000.0,
        rotation: 0.0,
    }
}

/// A pile of `back` at the back, then `front` layers that draw nothing.
fn pile(back: &str, front: usize) -> Face {
    let mut layers = vec![whole(back)];
    layers.extend((0..front).map(|_| whole("")));
    Face::Pile {
        layers,
        dimmed: false,
    }
}

#[test]
fn a_pile_draws_its_last_layers_and_none_behind_them() {
    let s = Scratch::new("pile-cut");
    let red = s.png("red.png", &square(16, 0, 16));
    // Exactly at the bound: every layer is drawn, the back one too.
    let at = pile(&red, MAX_LAYERS - 1);
    let out = logged(|| {
        let face = stack_face(&at, 16).unwrap();
        assert_eq!(
            alpha_at(&face.image, 8, 8),
            255,
            "the back layer at the bound"
        );
    });
    assert_eq!(out, "", "nothing cut, nothing said");
    // One over: the back one is the one left out.
    let over = pile(&red, MAX_LAYERS);
    let face = stack_face(&over, 16).unwrap();
    assert_eq!(
        alpha_at(&face.image, 8, 8),
        0,
        "the back layer past the bound"
    );
}

#[test]
fn what_is_drawn_is_the_last_layers_in_their_order() {
    let layers: Vec<Layer> = (0..MAX_LAYERS * 3)
        .map(|i| whole(&format!("/nonexistent/{i}.png")))
        .collect();
    let face = Face::Pile {
        layers: layers.clone(),
        dimmed: true,
    };
    let want = Face::Pile {
        layers: layers[MAX_LAYERS * 2..].to_vec(),
        dimmed: true,
    };
    assert_eq!(*drawn(&face), want);
    // At the bound, and any icon face, it is the face itself.
    let at = Face::Pile {
        layers: layers[..MAX_LAYERS].to_vec(),
        dimmed: false,
    };
    assert!(matches!(drawn(&at), std::borrow::Cow::Borrowed(f) if *f == at));
    let icon = Face::Icon {
        icon: "/nonexistent.png".into(),
        glyph: Some(whole("/nonexistent.png")),
        dimmed: false,
    };
    assert!(matches!(drawn(&icon), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn a_pile_far_over_the_bound_is_drawn_at_once_and_said_once() {
    // 100 000 layers of a real picture: each one past the bound would be
    // read and drawn, which takes far longer than the suite's bound.
    let s = Scratch::new("pile-far");
    let red = s.png("red.png", &square(16, 0, 16));
    let face = Face::Pile {
        layers: vec![whole(&red); 100_000],
        dimmed: false,
    };
    let out = logged(|| {
        for _ in 0..3 {
            let made = stack_face(&face, 64).unwrap();
            assert_eq!(alpha_at(&made.image, 32, 32), 255);
        }
    });
    assert_eq!(
        out,
        format!(
            "efny-dock: a stack's pile of 100000 layers: the dock draws the last {MAX_LAYERS}\n"
        )
    );
}
