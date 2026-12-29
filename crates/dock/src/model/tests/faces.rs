//! The stacks' faces in one `tiles`: however many layers they have between
//! them, a bounded number is read and drawn, and no stack loses its front.
use crate::art::bytes;
use crate::art::face::{MAX_BEHIND, MAX_LAYERS, reads, within};
use crate::log::sink::logged;
use crate::model::tile::{MAX_TILES, Pictures, Tile, prepare};

use crate::protocol::{Drag, Face, Layer, Tile as Sent};
use std::borrow::Cow;

/// The dock's pictures at this scale are 32 px, a [`cell`] of them 8.
const SCALE: f64 = 0.25;

/// An opaque square, removed when dropped.
struct Square(std::path::PathBuf);

impl Square {
    fn new(name: &str) -> Square {
        let file = format!("efny-dock-test-{}-{name}.png", std::process::id());
        let path = std::env::temp_dir().join(file);
        let opaque = image::Rgba([200, 10, 10, 255]);
        image::RgbaImage::from_pixel(8, 8, opaque)
            .save(&path)
            .unwrap();
        Square(path)
    }

    /// A layer over the `n`th of a tile's 16 cells, 4 by 4, and round again.
    fn cell(&self, n: usize) -> Layer {
        Layer {
            icon: self.0.display().to_string(),
            x: (n % 4) as f64 * 250.0,
            y: (n / 4 % 4) as f64 * 250.0,
            size: 250.0,
            rotation: 0.0,
        }
    }

    /// Stack `i`: a pile of `layers`, each over a cell of its own, the front
    /// one over the last. The front one's turns make each stack's face, cut
    /// or not, one no other stack has.
    fn pile(&self, i: usize, layers: usize) -> Sent {
        let mut all: Vec<Layer> = (0..layers).map(|n| self.cell(n)).collect();
        all[layers - 1].rotation = 360.0 * i as f64;
        stack(i, pile(all))
    }

    /// Stack `i`: a folder with a glyph, its icon's path spelt as no other
    /// stack's is.
    fn folder(&self, i: usize) -> Sent {
        let file = self.0.file_name().unwrap().display();
        let dir = self.0.parent().unwrap().display();
        let face = Face::Icon {
            icon: format!("{dir}/{}{file}", "./".repeat(i)),
            glyph: Some(self.cell(0)),
            dimmed: false,
        };
        stack(i, face)
    }
}

impl Drop for Square {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn pile(layers: Vec<Layer>) -> Face {
    Face::Pile {
        layers,
        dimmed: false,
    }
}

fn stack(i: usize, face: Face) -> Sent {
    Sent::Stack {
        drag: Drag::None,
        key: format!("s{i}"),
        name: "S".into(),
        face,
    }
}

/// Which cells of the tile's picture are drawn on.
fn cells(tile: &Tile) -> Vec<usize> {
    let (side, b) = bytes(&tile.icon.as_ref().unwrap().image).unwrap();
    assert_eq!(side, 32);
    let alpha = |n: usize| b[((n / 4 * 8 + 4) * 32 + n % 4 * 8 + 4) * 4 + 3];
    (0..16).filter(|&n| alpha(n) > 0).collect()
}

const CUT: &str = "efny-dock: the stacks have more than 128 layers behind their front ones: \
                   the dock draws only the front of the rest\n";

#[test]
fn one_line_of_500_piles_reads_a_bounded_number_of_layers() {
    let s = Square::new("line");
    let piles: Vec<Sent> = (0..MAX_TILES).map(|i| s.pile(i, MAX_LAYERS)).collect();
    let mut pictures = Pictures::default();
    // Each line has the whole budget, not what the last one left.
    for _ in 0..2 {
        let mut made = vec![];
        let mut read = 0;
        let out = logged(|| {
            read = reads::during(|| made = prepare(&piles, SCALE, &mut pictures));
        });
        assert_eq!(read, MAX_TILES + MAX_BEHIND);
        assert_eq!(out, CUT, "said once a run");
        // 8 piles have 15 behind the front, the ninth the 8 left.
        for (i, t) in made.iter().enumerate() {
            let first = match i {
                0..8 => 0,
                8 => 7,
                _ => 15,
            };
            assert_eq!(cells(t), (first..16).collect::<Vec<_>>(), "pile {i}");
        }
    }
}

#[test]
fn glyphs_count_and_a_folder_past_the_bound_is_drawn_without_one() {
    let s = Square::new("glyphs");
    let folders: Vec<Sent> = (0..MAX_TILES).map(|i| s.folder(i)).collect();
    let read = reads::during(|| {
        prepare(&folders, SCALE, &mut Pictures::default());
    });
    assert_eq!(read, MAX_TILES + MAX_BEHIND);
}

#[test]
fn the_hosts_piles_are_drawn_whole() {
    // As many of 3 layers (`STACK_PILE_ITEMS`) as the bound has room for,
    // and a stack of one layer after them, which needs none.
    let s = Square::new("host");
    let count = MAX_BEHIND / 2;
    let mut piles: Vec<Sent> = (0..count).map(|i| s.pile(i, 3)).collect();
    piles.push(s.pile(count, 1));
    let out = logged(|| {
        let made = prepare(&piles, SCALE, &mut Pictures::default());
        for t in &made[..count] {
            assert_eq!(cells(t), [0, 1, 2]);
        }
        assert_eq!(cells(&made[count]), [0]);
    });
    assert_eq!(out, "", "nothing cut, nothing said");
    // One layer more behind a front is one too many.
    piles.push(s.pile(count + 1, 2));
    let out = logged(|| {
        let made = prepare(&piles, SCALE, &mut Pictures::default());
        assert_eq!(cells(&made[count - 1]), [0, 1, 2]);
        assert_eq!(cells(&made[count + 1]), [1], "its front");
    });
    assert_eq!(out, CUT);
}

#[test]
fn a_face_within_what_is_left_is_itself_and_takes_its_layers() {
    let layer = || Layer {
        icon: String::new(),
        x: 0.0,
        y: 0.0,
        size: 1.0,
        rotation: 0.0,
    };
    let icon = |glyph| Face::Icon {
        icon: "/a.png".into(),
        glyph,
        dimmed: true,
    };
    // The face, what is left before, and after.
    for (face, before, after) in [
        (pile(vec![]), 0, 0),
        (pile(vec![layer()]), 0, 0),
        (pile(vec![layer(); 3]), 2, 0),
        (pile(vec![layer(); 3]), 9, 7),
        (icon(None), 0, 0),
        (icon(Some(layer())), 1, 0),
    ] {
        let mut left = before;
        let kept = within(Cow::Borrowed(&face), &mut left);
        assert!(matches!(kept, Cow::Borrowed(_)), "{face:?}");
        assert_eq!(left, after, "{face:?}");
    }
    let glyph = icon(Some(layer()));
    let cut = within(Cow::Borrowed(&glyph), &mut 0);
    assert_eq!(*cut, icon(None), "the folder, still dimmed");
    let dimmed = |sizes: &[f64]| Face::Pile {
        layers: sizes
            .iter()
            .map(|&size| Layer { size, ..layer() })
            .collect(),
        dimmed: true,
    };
    let three = dimmed(&[1.0, 2.0, 3.0]);
    for (before, kept) in [(0, &[3.0][..]), (1, &[2.0, 3.0])] {
        let mut left = before;
        let cut = within(Cow::Borrowed(&three), &mut left);
        assert_eq!(*cut, dimmed(kept), "its front, still dimmed");
        assert_eq!(left, 0);
    }
}

#[test]
fn faces_kept_from_the_last_line_count_too() {
    // Few enough that the second line finds every face in the cache.
    let s = Square::new("kept");
    let piles: Vec<Sent> = (0..60).map(|i| s.pile(i, 4)).collect();
    let mut pictures = Pictures::default();
    for read in [60 + MAX_BEHIND, 0] {
        let mut made = vec![];
        let reads = reads::during(|| made = prepare(&piles, SCALE, &mut pictures));
        assert_eq!(reads, read);
        // 42 piles have 3 behind the front, the next the 2 left.
        for (i, t) in made.iter().enumerate() {
            let first = match i {
                0..42 => 0,
                42 => 1,
                _ => 3,
            };
            assert_eq!(cells(t), (first..4).collect::<Vec<_>>(), "pile {i}");
        }
    }
}

#[test]
fn layers_a_long_pile_never_draws_take_nothing_from_the_next_stacks() {
    let s = Square::new("long");
    let piles = [s.pile(0, MAX_BEHIND + 2), s.pile(1, 3)];
    let mut made = vec![];
    let read = reads::during(|| made = prepare(&piles, SCALE, &mut Pictures::default()));
    assert_eq!(read, MAX_LAYERS + 3);
    assert_eq!(cells(&made[0]), (0..16).collect::<Vec<_>>());
    assert_eq!(cells(&made[1]), [0, 1, 2], "whole");
}

#[test]
fn a_face_cut_in_one_line_is_whole_in_the_next_with_room_for_it() {
    let s = Square::new("again");
    let last = || s.pile(MAX_TILES, 3);
    let mut crowd: Vec<Sent> = (0..MAX_BEHIND / 2).map(|i| s.pile(i, 3)).collect();
    crowd.push(last());
    let mut pictures = Pictures::default();
    let made = prepare(&crowd, SCALE, &mut pictures);
    assert_eq!(cells(made.last().unwrap()), [2], "its front");
    let made = prepare(&[last()], SCALE, &mut pictures);
    assert_eq!(cells(&made[0]), [0, 1, 2], "not the cut one kept");
}

#[test]
fn a_cached_face_redraws_when_an_icon_file_in_it_changes() {
    let s = Square::new("face-reload");
    let piles = [s.pile(0, 1)];
    let mut pictures = Pictures::default();
    let pixel = |tile: &Tile| {
        let (_, b) = bytes(&tile.icon.as_ref().unwrap().image).unwrap();
        b[((4 * 32 + 4) * 4)..][..4].to_vec()
    };

    let first = prepare(&piles, SCALE, &mut pictures);
    // Square starts as Rgba([200, 10, 10, 255]) -> BGRA [10, 10, 200, 255].
    assert_eq!(pixel(&first[0]), [10, 10, 200, 255]);
    assert_eq!(pictures.kept(), (0, 1));

    let staged = s.0.with_extension("new.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 200, 20, 255]))
        .save(&staged)
        .unwrap();
    std::fs::rename(&staged, &s.0).unwrap();

    let mut second = vec![];
    let read = reads::during(|| second = prepare(&piles, SCALE, &mut pictures));
    assert_eq!(read, 1, "re-read the changed layer");
    assert_eq!(pixel(&second[0]), [20, 200, 10, 255]);
    assert_eq!(pictures.kept(), (0, 1), "replaced in place");

    // A folder face with a glyph reloads too when its file changes.
    let folders = [s.folder(0)];
    let _ = prepare(&folders, SCALE, &mut pictures);
    image::RgbaImage::from_pixel(8, 8, image::Rgba([30, 40, 210, 255]))
        .save(&staged)
        .unwrap();
    std::fs::rename(&staged, &s.0).unwrap();
    let read = reads::during(|| second = prepare(&folders, SCALE, &mut pictures));
    assert_eq!(read, 2, "re-read folder and glyph");
}
