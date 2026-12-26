use super::support::{gvdb_writer::put, GResourceBuilder};
use crate::harvest::gresource::{self, decode_value, FLAG_COMPRESSED};
use crate::harvest::gvdb::{djb_hash, Gvdb};

fn bundle() -> Vec<u8> {
    GResourceBuilder::new()
        .file("/org/example/a.ui", b"<interface/>")
        .compressed("/org/example/ui/b.ui", "<interface><menu id=\"x\"/></interface>".repeat(20).as_bytes())
        .file("/org/other/c.css", b"")
        .build()
}

#[test]
fn lists_every_entry_and_directory() {
    let data = bundle();
    let db = Gvdb::open(&data).unwrap();
    let mut files: Vec<String> = db.entries().into_iter().map(|(n, _)| n).collect();
    files.sort();
    assert_eq!(files, ["/org/example/a.ui", "/org/example/ui/b.ui", "/org/other/c.css"]);
    let mut names = db.names();
    names.sort();
    assert_eq!(
        names,
        ["/", "/org/", "/org/example/", "/org/example/a.ui", "/org/example/ui/", "/org/example/ui/b.ui", "/org/other/", "/org/other/c.css"]
    );
}

#[test]
fn looks_up_by_hash_and_decodes_plain_and_compressed() {
    let data = bundle();
    let db = Gvdb::open(&data).unwrap();
    assert_eq!(gresource::lookup(&db, "/org/example/a.ui").unwrap().unwrap(), b"<interface/>");
    let b = gresource::lookup(&db, "/org/example/ui/b.ui").unwrap().unwrap();
    assert_eq!(b, "<interface><menu id=\"x\"/></interface>".repeat(20).as_bytes());
    assert_eq!(gresource::lookup(&db, "/org/other/c.css").unwrap().unwrap(), b"");
    assert!(db.lookup("/org/example/missing.ui").is_none());
    assert!(db.lookup("/org/example/").is_none(), "directories are not values");
    assert!(db.lookup("").is_none());
}

#[test]
fn length_comes_from_the_pointer_walk() {
    let data = bundle();
    assert_eq!(Gvdb::open(&data).unwrap().len(), data.len());
    let mut padded = data.clone();
    padded.extend_from_slice(b"trailing garbage after the blob");
    assert_eq!(Gvdb::open(&padded).unwrap().len(), data.len());
}

#[test]
fn opens_at_any_alignment() {
    let data = bundle();
    for shift in 1..8 {
        let mut buf = vec![0xeeu8; shift];
        buf.extend_from_slice(&data);
        let db = Gvdb::open(&buf[shift..]).unwrap();
        assert_eq!(db.len(), data.len());
        assert!(db.lookup("/org/example/a.ui").is_some());
    }
}

#[test]
fn every_truncation_is_rejected() {
    let data = bundle();
    for cut in 0..data.len() {
        assert!(Gvdb::open(&data[..cut]).is_err(), "accepted a bundle cut at {cut}");
    }
}

#[test]
fn corrupt_bytes_never_panic() {
    let data = bundle();
    for i in 0..data.len() {
        for v in [0x00u8, 0xff, 0x7f] {
            let mut d = data.clone();
            d[i] = v;
            if let Ok(db) = Gvdb::open(&d) {
                assert!(db.len() <= d.len());
                for (_, value) in db.entries() {
                    let _ = decode_value(value);
                }
                let _ = db.names();
                let _ = db.lookup("/org/example/a.ui");
            }
        }
    }
}

#[test]
fn false_magic_is_rejected() {
    assert_eq!(Gvdb::open(b"GVariant").unwrap_err().0, "no GVDB header");
    assert!(Gvdb::open(b"GVariant type string is invalid: '%s'\0\0\0\0").is_err());
    let mut d = vec![0u8; 64];
    d[..8].copy_from_slice(b"GVariant");
    put(&mut d, 16, 24);
    put(&mut d, 20, 4000);
    assert_eq!(Gvdb::open(&d).unwrap_err().0, "pointer out of range");
    put(&mut d, 8, 1);
    assert_eq!(Gvdb::open(&d).unwrap_err().0, "unsupported GVDB version");
    let mut root_in_header = vec![0u8; 64];
    root_in_header[..8].copy_from_slice(b"GVariant");
    put(&mut root_in_header, 16, 8);
    put(&mut root_in_header, 20, 32);
    assert!(Gvdb::open(&root_in_header).is_err());
    assert!(Gvdb::open(b"tnaiaVRG\0\0\0\0\0\0\0\0\x18\0\0\0\x20\0\0\0").is_err(), "byte-swapped magic");
}

/// A one-item file: header, table at 24 (no bloom, 1 bucket), one item.
fn one_item(kind: u8, value: (u32, u32), parent: u32) -> Vec<u8> {
    let mut d = vec![0u8; 24 + 12 + 24];
    d[..8].copy_from_slice(b"GVariant");
    put(&mut d, 16, 24);
    put(&mut d, 20, 60);
    put(&mut d, 28, 1);
    put(&mut d, 36 + 4, parent);
    put(&mut d, 36 + 8, 0);
    d[36 + 14] = kind;
    put(&mut d, 36 + 16, value.0);
    put(&mut d, 36 + 20, value.1);
    d
}

#[test]
fn structural_errors_are_rejected() {
    assert!(Gvdb::open(&one_item(b'v', (0, 0), u32::MAX)).is_ok());
    assert_eq!(Gvdb::open(&one_item(b'v', (4, 8), u32::MAX)).unwrap_err().0, "misaligned pointer");
    assert_eq!(Gvdb::open(&one_item(b'v', (16, 8), u32::MAX)).unwrap_err().0, "pointer out of range");
    assert_eq!(Gvdb::open(&one_item(b'v', (0, 0), 5)).unwrap_err().0, "item parent out of range");
    assert_eq!(Gvdb::open(&one_item(b'?', (0, 0), u32::MAX)).unwrap_err().0, "unknown item type");
    assert_eq!(Gvdb::open(&one_item(b'L', (0, 6), u32::MAX)).unwrap_err().0, "list size is not a whole number of entries");
    // A list entry at 0..4 reads "GVar" as an index: far out of range.
    assert_eq!(Gvdb::open(&one_item(b'L', (0, 4), u32::MAX)).unwrap_err().0, "list entry out of range");
    // A table that contains itself must not recurse forever.
    assert_eq!(Gvdb::open(&one_item(b'H', (24, 60), u32::MAX)).unwrap_err().0, "too many nested tables");
    let mut ragged = one_item(b'v', (0, 0), u32::MAX);
    put(&mut ragged, 20, 59);
    assert_eq!(Gvdb::open(&ragged).unwrap_err().0, "hash table size is not a whole number of items");
    let mut huge = one_item(b'v', (0, 0), u32::MAX);
    put(&mut huge, 24, (1 << 27) - 1);
    assert_eq!(Gvdb::open(&huge).unwrap_err().0, "hash table header out of range");
}

#[test]
fn a_parent_cycle_hides_the_entry_instead_of_looping() {
    let d = one_item(b'v', (0, 0), 0); // its own parent
    let db = Gvdb::open(&d).unwrap();
    assert!(db.entries().is_empty());
    assert!(db.names().is_empty());
}

#[test]
fn djb_hash_uses_signed_chars() {
    assert_eq!(djb_hash(""), 5381);
    assert_eq!(djb_hash("a"), 5381 * 33 + 97);
    let expected = ((5381u32.wrapping_mul(33)).wrapping_add(0xc3u8 as i8 as u32)).wrapping_mul(33).wrapping_add(0xa9u8 as i8 as u32);
    assert_eq!(djb_hash("é"), expected);
}

fn value(size: u32, flags: u32, payload: &[u8], vtype: &[u8]) -> Vec<u8> {
    let mut v = size.to_le_bytes().to_vec();
    v.extend_from_slice(&flags.to_le_bytes());
    v.extend_from_slice(payload);
    v.push(0);
    v.extend_from_slice(vtype);
    v
}

/// zlib stream made with Python's `zlib.compress(..., 9)`, independent of
/// the writer (which uses miniz_oxide to compress).
const PY_ZLIB: &[u8] = &[
    0x78, 0xda, 0xb3, 0xc9, 0xcc, 0x2b, 0x49, 0x2d, 0x4a, 0x4b, 0x4c, 0x4e, 0xb5, 0xb3, 0xc9, 0x4d, 0xcd, 0x2b, 0x55,
    0xc8, 0x4c, 0xb1, 0x55, 0xca, 0x55, 0xd2, 0xb7, 0xb3, 0xd1, 0x47, 0xc8, 0x00, 0x00, 0xf6, 0xd7, 0x0c, 0xbf,
];

#[test]
fn decode_value_handles_every_shape() {
    let plain = b"<interface><menu id=\"m\"/></interface>";
    assert_eq!(decode_value(&value(37, FLAG_COMPRESSED, PY_ZLIB, b"(uuay)")).unwrap(), plain);
    assert_eq!(decode_value(&value(3, 0, b"abc\0", b"(uuay)")).unwrap(), b"abc");
    assert_eq!(decode_value(&value(3, 0, b"abc", b"(uuay)")).unwrap(), b"abc");
    assert!(decode_value(&value(9, 0, b"abc", b"(uuay)")).is_err(), "size beyond the data");
    assert!(decode_value(&value(36, FLAG_COMPRESSED, PY_ZLIB, b"(uuay)")).is_err(), "inflates past the size");
    assert!(decode_value(&value(38, FLAG_COMPRESSED, PY_ZLIB, b"(uuay)")).is_err(), "inflates short");
    assert!(decode_value(&value(37, FLAG_COMPRESSED, &PY_ZLIB[..20], b"(uuay)")).is_err(), "truncated stream");
    assert!(decode_value(&value(37, FLAG_COMPRESSED, b"not zlib at all", b"(uuay)")).is_err());
    assert!(decode_value(&value(u32::MAX, FLAG_COMPRESSED, PY_ZLIB, b"(uuay)")).is_err(), "absurd size");
    assert!(decode_value(&value(3, 0, b"abc", b"s")).is_err(), "wrong type");
    assert!(decode_value(b"no nul here").is_err());
    assert!(decode_value(b"\0(uuay)").is_err(), "too short");
    assert!(decode_value(b"").is_err());
}
