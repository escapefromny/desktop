//! What holding a font file in memory must not change: where its faces are
//! in the database. usvg's fallback takes the first face in database order
//! that has the glyph, so a collection's faces out of order draw a CJK
//! label in another of its faces (its last, monospaced, Hong Kong one) from
//! the second label on.
use std::path::PathBuf;

use resvg::usvg::fontdb::{Database, Family, Source};

use super::Scratch;
use super::sfnt::{KIB, font_of};
use crate::art::fonts::{MAX_HELD, hold};

/// The files of these tests: each a face of each of its families.
const FILES: [(&str, &[&str]); 3] = [
    ("a.ttf", &["Efny A"]),
    ("three.ttc", &["Efny C0", "Efny C1", "Efny C2"]),
    ("b.ttf", &["Efny B"]),
];

/// A database of [`FILES`] in `s`, loaded in that order, and their paths.
fn loaded(s: &Scratch) -> (Database, Vec<PathBuf>) {
    let mut db = Database::new();
    let paths = FILES.map(|(name, families)| {
        let path = PathBuf::from(s.file(name, &font_of(families, KIB)));
        db.load_font_file(&path).unwrap();
        path
    });
    (db, paths.to_vec())
}

/// Each face's family, PostScript name and index in its file, and whether
/// it is held, in the database's order.
fn order(db: &Database) -> Vec<(String, String, u32, bool)> {
    let face = |f: &resvg::usvg::fontdb::FaceInfo| {
        let held = matches!(f.source, Source::Binary(_));
        let family = f.families[0].0.clone();
        (family, f.post_script_name.clone(), f.index, held)
    };
    db.faces().map(face).collect()
}

/// `order` without whether each face is held.
fn names(db: &Database) -> Vec<(String, String, u32)> {
    order(db)
        .into_iter()
        .map(|(f, p, i, _)| (f, p, i))
        .collect()
}

#[test]
fn holding_files_keeps_every_face_where_it_was() {
    let s = Scratch::new("fonts-order");
    let (db, paths) = loaded(&s);
    let before = names(&db);
    let families: Vec<&str> = before.iter().map(|(f, _, _)| f.as_str()).collect();
    assert_eq!(
        families,
        ["Efny A", "Efny C0", "Efny C1", "Efny C2", "Efny B"]
    );
    // Which files (by FILES' index) are held, alone and together, in
    // either order.
    for held in [&[1][..], &[0], &[2], &[0, 1, 2], &[2, 1, 0], &[1, 1]] {
        let mut db = db.clone();
        let files: Vec<PathBuf> = held.iter().map(|&i| paths[i].clone()).collect();
        assert!(hold(&mut db, &files, MAX_HELD) > 0, "{held:?}");
        assert_eq!(names(&db), before, "holding {held:?}");
        let file_of = [0, 1, 1, 1, 2];
        let in_memory: Vec<bool> = order(&db).iter().map(|f| f.3).collect();
        let expected: Vec<bool> = file_of.iter().map(|i| held.contains(i)).collect();
        assert_eq!(in_memory, expected, "holding {held:?}");
    }
}

#[test]
fn holding_one_file_after_another_keeps_the_order_too() {
    let s = Scratch::new("fonts-order-again");
    let (mut db, paths) = loaded(&s);
    let before = names(&db);
    for path in [&paths[2], &paths[1], &paths[0]] {
        hold(&mut db, std::slice::from_ref(path), MAX_HELD);
        assert_eq!(names(&db), before, "after {path:?}");
    }
    assert!(order(&db).iter().all(|f| f.3), "all held");
}

#[test]
fn a_file_changed_since_it_was_loaded_is_held_as_it_is_now_where_it_was() {
    let s = Scratch::new("fonts-order-changed");
    let (mut db, paths) = loaded(&s);
    // A face of the database's that is gone leaves room before the others.
    let first = db.faces().next().unwrap().id;
    db.remove_face(first);
    let four = ["Efny C0", "Efny C1", "Efny C2", "Efny C3"];
    s.file("three.ttc", &font_of(&four, KIB));
    hold(&mut db, &paths[1..2], MAX_HELD);
    let families: Vec<String> = names(&db).into_iter().map(|(f, _, _)| f).collect();
    assert_eq!(
        families,
        ["Efny C0", "Efny C1", "Efny C2", "Efny C3", "Efny B"]
    );
}

#[test]
fn holding_keeps_the_generic_families() {
    let s = Scratch::new("fonts-generic");
    let (mut db, paths) = loaded(&s);
    let generic = [
        Family::Serif,
        Family::SansSerif,
        Family::Cursive,
        Family::Fantasy,
        Family::Monospace,
    ];
    db.set_serif_family("Efny Serif");
    db.set_sans_serif_family("Efny A");
    db.set_cursive_family("Efny Cursive");
    db.set_fantasy_family("Efny Fantasy");
    db.set_monospace_family("Efny B");
    let before: Vec<String> = generic.iter().map(|f| db.family_name(f).into()).collect();
    hold(&mut db, &paths, MAX_HELD);
    let after: Vec<String> = generic.iter().map(|f| db.family_name(f).into()).collect();
    assert_eq!(after, before);
}

#[test]
fn holding_nothing_leaves_the_database_as_it_was() {
    let s = Scratch::new("fonts-none");
    let (mut db, paths) = loaded(&s);
    let ids: Vec<_> = db.faces().map(|f| f.id).collect();
    // Nothing fits, and nothing named is in the database.
    assert_eq!(hold(&mut db, &paths, KIB - 1), 0);
    assert_eq!(hold(&mut db, &[s.0.join("none.ttf")], MAX_HELD), 0);
    assert_eq!(db.faces().map(|f| f.id).collect::<Vec<_>>(), ids);
    assert!(order(&db).iter().all(|f| !f.3), "none held");
}
