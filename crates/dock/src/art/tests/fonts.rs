//! The fonts labels use, held in memory within a bound, so that measuring
//! a label opens and maps no font file: tried on font files of the test's
//! own ([`super::sfnt`]), and on the system's.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use resvg::usvg::fontdb::{Database, FaceInfo, ID, Source};
use resvg::usvg::{self, FontResolver};

use super::sfnt::{FAMILY, KIB, database, sources};
use super::*;
use crate::art::fonts::{self, CHOSEN, Fonts, MAX_HELD, files_of, hold, remembering};

#[test]
fn files_are_held_while_they_fit_in_the_bound_in_all() {
    let s = Scratch::new("fonts-bound");
    let fonts = [
        ("a.ttf", FAMILY, 1, 4 * KIB),
        ("b.ttf", FAMILY, 1, 4 * KIB),
        ("c.ttf", FAMILY, 1, 4 * KIB),
        ("other.ttf", "Efny Other", 1, KIB),
    ];
    for (max, held) in [
        (10 * KIB, 8 * KIB),
        (12 * KIB, 12 * KIB),
        (12 * KIB - 1, 8 * KIB),
        (4 * KIB, 4 * KIB),
        (4 * KIB - 1, 0),
        (0, 0),
    ] {
        let (mut db, _) = database(&s, &fonts);
        let files = files_of(&db, FAMILY);
        assert_eq!(files.len(), 3);
        assert_eq!(hold(&mut db, &files, max), held, "within {max}");
        let moved = held / (4 * KIB);
        assert_eq!(sources(&db, FAMILY), (moved, 3 - moved), "within {max}");
        assert_eq!(sources(&db, "Efny Other"), (0, 1), "not its family");
    }
}

#[test]
fn a_file_of_several_faces_is_held_once_however_often_it_is_named() {
    let s = Scratch::new("fonts-collection");
    let (mut db, paths) = database(&s, &[("two.ttc", FAMILY, 2, 4 * KIB)]);
    // Loaded twice: four faces, all from one file.
    db.load_font_file(&paths[0]).unwrap();
    assert_eq!(sources(&db, FAMILY), (0, 4));
    let files = files_of(&db, FAMILY);
    assert_eq!(files.len(), 4);
    assert_eq!(hold(&mut db, &files, MAX_HELD), 4 * KIB, "read once");
    assert_eq!(sources(&db, FAMILY), (2, 0), "its two faces, once each");
    assert_eq!(hold(&mut db, &files, MAX_HELD), 0, "nothing left to hold");
}

#[test]
fn a_file_that_cannot_be_read_stays_a_file() {
    let s = Scratch::new("fonts-gone");
    let (mut db, paths) = database(&s, &[("gone.ttf", FAMILY, 1, KIB)]);
    std::fs::remove_file(&paths[0]).unwrap();
    assert_eq!(hold(&mut db, &paths, MAX_HELD), 0);
    assert_eq!(sources(&db, FAMILY), (0, 1));
}

/// A database with a face from `path`, and the face's id.
fn one_face(path: &Path) -> (Database, ID) {
    let mut db = Database::new();
    let id = db.push_face_info(FaceInfo {
        id: ID::dummy(),
        source: Source::File(path.into()),
        index: 0,
        families: vec![(FAMILY.into(), usvg::fontdb::Language::English_UnitedStates)],
        post_script_name: "Face0".into(),
        style: usvg::fontdb::Style::Normal,
        weight: usvg::fontdb::Weight::NORMAL,
        stretch: usvg::fontdb::Stretch::Normal,
        monospaced: false,
    });
    (db, id)
}

#[test]
fn a_fallback_is_chosen_once_and_its_file_wanted_once() {
    let (db, id) = one_face(Path::new("/fallback.ttf"));
    let mut db = Arc::new(db);
    let asked = Arc::new(Mutex::new(vec![]));
    let log = asked.clone();
    let inner: usvg::FallbackSelectionFn<'static> = Box::new(move |c, _, _| {
        log.lock().unwrap().push(c);
        (c != 'x').then_some(id)
    });
    let wanted = Arc::default();
    let select = remembering(inner, Arc::clone(&wanted));
    let base = [ID::dummy()];
    assert_eq!(select('書', &base, &mut db), Some(id));
    assert_eq!(select('書', &base, &mut db), Some(id), "remembered");
    assert_eq!(select('書', &[], &mut db), Some(id), "other faces used");
    assert_eq!(select('x', &base, &mut db), None);
    assert_eq!(select('x', &base, &mut db), None, "none is remembered too");
    assert_eq!(*asked.lock().unwrap(), ['書', '書', 'x']);
    assert_eq!(*wanted.lock().unwrap(), [PathBuf::from("/fallback.ttf")]);
    // Bounded: three choices so far; CHOSEN are all remembered, and the
    // next starts again.
    for c in (0x4e00..0x4e00 + CHOSEN as u32 - 3).filter_map(char::from_u32) {
        select(c, &base, &mut db);
    }
    let before = asked.lock().unwrap().len();
    select('x', &base, &mut db);
    assert_eq!(asked.lock().unwrap().len(), before, "CHOSEN remembered");
    select('\u{9000}', &base, &mut db);
    select('x', &base, &mut db);
    assert_eq!(asked.lock().unwrap().len(), before + 2, "then forgotten");
    assert_eq!(wanted.lock().unwrap().len(), 1, "a file is wanted once");
}

#[test]
fn a_fallback_face_a_label_needed_is_held_once_if_it_fits() {
    let s = Scratch::new("fonts-fallback");
    let fonts = [
        ("label.ttf", FAMILY, 1, 4 * KIB),
        ("cjk.ttc", "Efny CJK", 2, 4 * KIB),
        ("huge.ttf", "Efny Huge", 1, 8 * KIB),
    ];
    let (db, paths) = database(&s, &fonts);
    let mut f = Fonts::new(db, FAMILY, 12 * KIB);
    assert_eq!(f.held, 4 * KIB, "the label family, from the start");
    let first = f.current();
    assert!(
        Arc::ptr_eq(&first, &f.current()),
        "nothing wanted: the same"
    );
    f.wanted.lock().unwrap().push(paths[1].clone());
    let second = f.current();
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(sources(&second.fontdb, "Efny CJK"), (2, 0));
    assert_eq!(sources(&second.fontdb, FAMILY), (1, 0), "still held");
    assert_eq!(f.held, 8 * KIB);
    // Wanted again, or one that does not fit: nothing is made again.
    f.wanted
        .lock()
        .unwrap()
        .extend([paths[1].clone(), paths[2].clone()]);
    assert!(Arc::ptr_eq(&second, &f.current()));
    assert_eq!(sources(&f.current().fontdb, "Efny Huge"), (0, 1));
    assert_eq!(f.held, 8 * KIB);
    f.wanted.lock().unwrap().push(paths[2].clone());
    assert!(Arc::ptr_eq(&second, &f.current()), "not tried again");
    assert!(f.wanted.lock().unwrap().is_empty());
}

/// Chooses a face of "Efny CJK" for any character, as the system's
/// fallback chooses a CJK face for a CJK one.
fn cjk() -> usvg::FallbackSelectionFn<'static> {
    let named = |f: &&FaceInfo| f.families.iter().any(|(n, _)| n == "Efny CJK");
    Box::new(move |_, _, db| db.faces().find(named).map(|f| f.id))
}

#[test]
fn the_labels_options_remember_the_fallback_they_choose_and_it_is_held() {
    let s = Scratch::new("fonts-chooser");
    let fonts = [
        ("label.ttf", FAMILY, 1, 4 * KIB),
        ("cjk.ttc", "Efny CJK", 2, 4 * KIB),
    ];
    let (db, paths) = database(&s, &fonts);
    let mut f = Fonts::choosing(db, FAMILY, MAX_HELD, cjk);
    // As a label that needs a fallback face asks for it.
    let ask = |o: &usvg::Options<'static>| {
        let mut db = Arc::clone(&o.fontdb);
        let id = (o.font_resolver.select_fallback)('書', &[ID::dummy()], &mut db);
        db.face_source(id.expect("a face is chosen")).unwrap().0
    };
    let first = f.current();
    assert!(matches!(ask(&first), Source::File(_)));
    assert_eq!(*f.wanted.lock().unwrap(), [paths[1].clone()]);
    let second = f.current();
    assert!(!Arc::ptr_eq(&first, &second), "made again");
    assert_eq!(sources(&second.fontdb, "Efny CJK"), (2, 0));
    // The new options choose the same face, from memory, and want nothing.
    assert!(matches!(ask(&second), Source::Binary(_)));
    assert!(f.wanted.lock().unwrap().is_empty());
    assert!(Arc::ptr_eq(&second, &f.current()));
}

/// The bytes `o`'s fonts hold in memory, each file once.
fn held_bytes(o: &usvg::Options<'_>) -> usize {
    let mut seen = std::collections::HashSet::new();
    let binary = o.fontdb.faces().filter_map(|f| match &f.source {
        Source::Binary(b) => seen
            .insert(Arc::as_ptr(b).cast::<u8>())
            .then(|| (**b).as_ref().len()),
        _ => None,
    });
    binary.sum()
}

#[test]
fn the_labels_fonts_hold_what_fits_and_leave_only_what_does_not() {
    // The system's, so it differs from one machine to another: what holds
    // on any of them is that no more than MAX_HELD is held, and that a
    // face of the label family or of a fallback a label needed is left as
    // a file only if it did not fit.
    // A fallback a label needed is held for the labels after it.
    for _ in 0..3 {
        let _ = line("書類 🎉 Documents", 13.0, 1000.0);
    }
    let o = fonts::options();
    let held = held_bytes(&o);
    assert!(held <= MAX_HELD, "{held} bytes held");
    let mut db = Arc::clone(&o.fontdb);
    let base: Vec<ID> = db
        .faces()
        .filter(|f| f.families.iter().any(|(n, _)| *n == o.font_family))
        .map(|f| f.id)
        .take(1)
        .collect();
    let fallback = FontResolver::default_fallback_selector();
    let mut left = files_of(&o.fontdb, &o.font_family);
    for c in ['書', '🎉'] {
        let chosen = base.first().and_then(|_| fallback(c, &base, &mut db));
        if let Some((Source::File(path), _)) = chosen.and_then(|id| db.face_source(id)) {
            left.push(path);
        }
    }
    for path in left {
        let size = std::fs::metadata(&path).map_or(u64::MAX, |m| m.len());
        assert!(
            size > (MAX_HELD - held) as u64,
            "{path:?} fits but is a file"
        );
    }
}

#[test]
fn held_faces_measure_as_their_files_do() {
    let mut db = Database::new();
    db.load_system_fonts();
    let Some(family) = db
        .faces()
        .find(|f| matches!(f.source, Source::File(_)))
        .and_then(|f| Some(f.families.first()?.0.clone()))
    else {
        return;
    };
    let mut o = usvg::Options {
        font_family: family.clone(),
        ..usvg::Options::default()
    };
    o.fontdb = Arc::new(db);
    let before = line_in(&o, "Documents and Settings", 13.0, 1000.0);
    let files = files_of(&o.fontdb, &family);
    hold(o.fontdb_mut(), &files, usize::MAX);
    assert_eq!(sources(&o.fontdb, &family).1, 0, "{family:?} is held");
    let after = line_in(&o, "Documents and Settings", 13.0, 1000.0);
    assert!(before.width > 1.0, "{family:?} draws");
    assert_eq!((after.width, after.text), (before.width, before.text));
}
