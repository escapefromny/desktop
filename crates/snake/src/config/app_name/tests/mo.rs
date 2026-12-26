use std::path::PathBuf;

use super::{mo_bytes, put};
use crate::config::app_name::mo::{catalogs, lookup, translate};

const PAIRS: [(&[u8], &[u8]); 5] = [
    (b"", b"Content-Type: text/plain; charset=UTF-8\n"),
    (b"Color", b"Colour"),
    (b"Empty", b""),
    (b"File\0Files", b"Datei\0Dateien"),
    (b"Latin", b"\xe9t\xe9"),
];

#[test]
fn finds_a_message_in_either_byte_order() {
    for big in [false, true] {
        let mo = mo_bytes(&PAIRS, big);
        assert_eq!(
            lookup(&mo, "Color").as_deref(),
            Some("Colour"),
            "big endian: {big}"
        );
        assert_eq!(lookup(&mo, "Missing"), None);
    }
}

#[test]
fn plural_entries_match_on_the_singular_and_give_the_first_form() {
    let mo = mo_bytes(&PAIRS, false);
    assert_eq!(lookup(&mo, "File").as_deref(), Some("Datei"));
    assert_eq!(lookup(&mo, "Files"), None);
}

#[test]
fn empty_or_non_utf8_translations_are_none() {
    let mo = mo_bytes(&PAIRS, false);
    assert_eq!(lookup(&mo, "Empty"), None);
    assert_eq!(lookup(&mo, "Latin"), None);
}

#[test]
fn damaged_catalogs_are_none() {
    let mo = mo_bytes(&PAIRS, false);
    assert_eq!(lookup(b"", "Color"), None);
    assert_eq!(lookup(&mo[..20], "Color"), None, "truncated header");
    assert_eq!(lookup(&mo[..40], "Color"), None, "truncated tables");
    let mut bad_magic = mo.clone();
    bad_magic[0] ^= 0xff;
    assert_eq!(lookup(&bad_magic, "Color"), None);
    let mut revision = mo.clone();
    revision[6] = 2; // major revision 2
    assert_eq!(lookup(&revision, "Color"), None);
    let mut minor = mo.clone();
    minor[4] = 1; // minor revisions are fine
    assert_eq!(lookup(&minor, "Color").as_deref(), Some("Colour"));
    let mut huge = mo;
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes()); // a count past the data
    assert_eq!(lookup(&huge, "Color"), None);
}

#[test]
fn catalogs_are_languages_then_directories() {
    let dirs = [PathBuf::from("/lp"), PathBuf::from("/loc")];
    let langs = ["de_DE".to_string(), "de".to_string()];
    let want: Vec<PathBuf> = ["/lp/de_DE", "/loc/de_DE", "/lp/de", "/loc/de"]
        .iter()
        .map(|d| PathBuf::from(d).join("LC_MESSAGES/app.mo"))
        .collect();
    assert_eq!(catalogs("app", &langs, &dirs), want);
    assert!(catalogs("", &langs, &dirs).is_empty());
    assert!(catalogs("../x", &langs, &dirs).is_empty());
}

#[test]
fn translate_takes_the_first_catalog_with_the_message() {
    let root = tempfile::TempDir::new().unwrap();
    let r = root.path();
    put(
        r,
        "a/LC_MESSAGES/d.mo",
        &mo_bytes(&[(b"Other", b"Andere")], false),
    );
    put(
        r,
        "b/LC_MESSAGES/d.mo",
        &mo_bytes(&[(b"Color", b"Farbe")], false),
    );
    put(
        r,
        "c/LC_MESSAGES/d.mo",
        &mo_bytes(&[(b"Color", b"Couleur")], false),
    );
    let cats: Vec<PathBuf> = ["missing", "a", "b", "c"]
        .iter()
        .map(|l| r.join(l).join("LC_MESSAGES/d.mo"))
        .collect();
    assert_eq!(translate("Color", &cats).as_deref(), Some("Farbe"));
    assert_eq!(translate("Nope", &cats), None);
}
