//! Font files of the tests' own: a `name` table is all a font database
//! reads, so a face is a family name and a PostScript name, and a file of
//! them is a few hundred bytes, padded to whatever size a test needs.
use std::path::PathBuf;

use resvg::usvg::fontdb::{Database, Source};

use super::Scratch;

pub(super) const FAMILY: &str = "Efny Test Sans";
pub(super) const KIB: usize = 1024;

/// The bytes of one face's `name` table: `family`, and `face` as its
/// PostScript name.
fn name_table(family: &str, face: &str) -> Vec<u8> {
    let utf16 = |s: &str| {
        s.encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect::<Vec<u8>>()
    };
    let (fam, ps) = (utf16(family), utf16(face));
    let mut t = vec![];
    let u16s = |t: &mut Vec<u8>, v: &[u16]| v.iter().for_each(|x| t.extend(x.to_be_bytes()));
    u16s(&mut t, &[0, 2, 6 + 2 * 12]);
    // Windows, Unicode BMP, English (US): family (1), PostScript name (6).
    u16s(&mut t, &[3, 1, 0x409, 1, fam.len() as u16, 0]);
    u16s(&mut t, &[3, 1, 0x409, 6, ps.len() as u16, fam.len() as u16]);
    t.extend(fam);
    t.extend(ps);
    t
}

/// A font file of a face of each of `families`, in that order (a
/// collection when more than one), padded to `size` bytes.
pub(super) fn font_of(families: &[&str], size: usize) -> Vec<u8> {
    let faces = families.len();
    let head = if faces > 1 { 12 + 4 * faces } else { 0 };
    let mut out = vec![];
    if faces > 1 {
        out.extend(b"ttcf");
        out.extend(0x0001_0000u32.to_be_bytes());
        out.extend((faces as u32).to_be_bytes());
    }
    let mut bodies = vec![];
    for (i, family) in families.iter().enumerate() {
        let at = head + bodies.len();
        if faces > 1 {
            out.extend((at as u32).to_be_bytes());
        }
        let table = name_table(family, &format!("Face{i}"));
        // One table, `name`, right after its directory; offsets are from
        // the start of the file.
        let mut b = vec![];
        b.extend(0x0001_0000u32.to_be_bytes());
        b.extend([0, 1, 0, 16, 0, 0, 0, 0]);
        b.extend(b"name");
        b.extend(0u32.to_be_bytes());
        b.extend(((at + 28) as u32).to_be_bytes());
        b.extend((table.len() as u32).to_be_bytes());
        b.extend(table);
        b.resize(b.len().next_multiple_of(4), 0);
        bodies.extend(b);
    }
    out.extend(bodies);
    assert!(out.len() <= size, "{} bytes", out.len());
    out.resize(size, 0);
    out
}

/// A font file of `faces` faces of `family`, padded to `size` bytes.
pub(super) fn font(family: &str, faces: usize, size: usize) -> Vec<u8> {
    font_of(&vec![family; faces], size)
}

/// A database of `fonts` written to `dir`: (file name, family, faces, size).
pub(super) fn database(
    dir: &Scratch,
    fonts: &[(&str, &str, usize, usize)],
) -> (Database, Vec<PathBuf>) {
    let mut db = Database::new();
    let paths = fonts.iter().map(|&(name, family, faces, size)| {
        let path = PathBuf::from(dir.file(name, &font(family, faces, size)));
        db.load_font_file(&path).unwrap();
        path
    });
    let paths = paths.collect();
    (db, paths)
}

/// Faces of `family` in memory and in files.
pub(super) fn sources(db: &Database, family: &str) -> (usize, usize) {
    let of = db
        .faces()
        .filter(|f| f.families.iter().any(|(n, _)| n == family));
    of.fold((0, 0), |(mem, file), f| match f.source {
        Source::Binary(_) => (mem + 1, file),
        _ => (mem, file + 1),
    })
}
