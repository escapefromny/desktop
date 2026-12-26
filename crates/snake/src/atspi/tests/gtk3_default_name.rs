//! GTK's own name for an unnamed menu button, by the app's locale
//! (`atspi::gtk3::default_name`, RB2-1): the environment's languages, the
//! names gettext tries, and the `.mo` lookup.

use std::path::Path;

use crate::atspi::gtk3::{candidates, languages, lookup, names_for};

/// A GNU `.mo` catalog of `pairs` (sorted by msgid, as msgfmt writes).
fn mo(pairs: &[(&[u8], &[u8])], big: bool) -> Vec<u8> {
    let w = |v: usize| if big { (v as u32).to_be_bytes() } else { (v as u32).to_le_bytes() };
    let n = pairs.len();
    let (originals, translations) = (28, 28 + 8 * n);
    let mut strings = Vec::new();
    let mut at = 28 + 16 * n;
    let mut table = |s: &[u8], out: &mut Vec<u8>| {
        out.extend(w(s.len()));
        out.extend(w(at));
        strings.extend(s);
        strings.push(0);
        at += s.len() + 1;
    };
    let (mut o, mut t) = (Vec::new(), Vec::new());
    for (id, _) in pairs {
        table(id, &mut o);
    }
    for (_, tr) in pairs {
        table(tr, &mut t);
    }
    let mut out = Vec::new();
    for v in [0x9504_12de, 0, n, originals, translations, 0, 0] {
        out.extend(w(v));
    }
    out.extend(o);
    out.extend(t);
    out.extend(strings);
    out
}

fn env(vars: &[&str]) -> Vec<u8> {
    vars.iter().flat_map(|v| v.bytes().chain([0])).collect()
}

#[test]
fn lookup_finds_the_plain_msgid_in_either_byte_order() {
    let pairs: &[(&[u8], &[u8])] = &[
        (b"", b"Content-Type: text/plain; charset=UTF-8\n"),
        (b"Main Menu", b"Hauptmen\xc3\xbc"),
        (b"Menu", "Menü".as_bytes()),
        (b"keyboard label\x04Menu", b"Men\xc3\xbctaste"),
    ];
    for big in [false, true] {
        assert_eq!(lookup(&mo(pairs, big), b"Menu").as_deref(), Some("Menü"), "big={big}");
    }
    // A plural entry: the first form.
    let plural: &[(&[u8], &[u8])] = &[(b"Menu", b"Men\xc3\xbc\0Men\xc3\xbcs")];
    assert_eq!(lookup(&mo(plural, false), b"Menu").as_deref(), Some("Menü"));
}

#[test]
fn lookup_refuses_what_is_not_a_translation() {
    let only_context: &[(&[u8], &[u8])] = &[(b"keyboard label\x04Menu", b"Taste")];
    assert_eq!(lookup(&mo(only_context, false), b"Menu"), None);
    let empty: &[(&[u8], &[u8])] = &[(b"Menu", b"")];
    assert_eq!(lookup(&mo(empty, false), b"Menu"), None);
    let latin1: &[(&[u8], &[u8])] = &[(b"Menu", b"Men\xfc")];
    assert_eq!(lookup(&mo(latin1, false), b"Menu"), None);
    let good = mo(&[(b"Menu", b"Menu Fr")], false);
    // Not a catalog; a revision it does not know; cut short anywhere.
    assert_eq!(lookup(b"\0\0\0\0", b"Menu"), None);
    let mut bad_rev = good.clone();
    bad_rev[4..8].copy_from_slice(&0x0002_0000u32.to_le_bytes());
    assert_eq!(lookup(&bad_rev, b"Menu"), None);
    for cut in 0..good.len() - 1 {
        // Never panics; the last byte is the NUL after the translation.
        assert_eq!(lookup(&good[..cut], b"Menu"), None, "cut at {cut}");
    }
    // A count past the end of the file is refused, not iterated.
    let mut huge = good.clone();
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(lookup(&huge, b"Menu"), None);
    let mut out_of_range = good;
    out_of_range[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(lookup(&out_of_range, b"Menu"), None);
}

#[test]
fn languages_follow_gettexts_variables() {
    assert_eq!(languages(&env(&["LANG=de_DE.UTF-8"])), ["de_DE.UTF-8"]);
    // LC_ALL wins over LC_MESSAGES over LANG; LANGUAGE's list comes first.
    assert_eq!(languages(&env(&["LANG=de_DE.UTF-8", "LC_MESSAGES=fr_FR.UTF-8", "LC_ALL=it_IT.UTF-8"])), ["it_IT.UTF-8"]);
    assert_eq!(languages(&env(&["LANG=de_DE.UTF-8", "LC_MESSAGES=fr_FR.UTF-8"])), ["fr_FR.UTF-8"]);
    assert_eq!(languages(&env(&["LANGUAGE=sv:nb::de", "LANG=de_DE.UTF-8"])), ["sv", "nb", "de", "de_DE.UTF-8"]);
    // An empty variable counts as unset; the last of a repeated one wins.
    assert_eq!(languages(&env(&["LC_ALL=", "LANG=es_ES", "LANG=pt_BR"])), ["pt_BR"]);
    // C and POSIX translate nothing; nothing set, nothing read.
    assert!(languages(&env(&["LANG=C.UTF-8"])).is_empty());
    assert!(languages(&env(&["LC_ALL=POSIX", "LANG=de_DE"])).is_empty());
    assert!(languages(b"").is_empty());
    // Not a variable of that name.
    assert!(languages(&env(&["XLANG=de_DE", "LANGX=de"])).is_empty());
}

#[test]
fn languages_never_name_a_path() {
    for bad in ["../../etc", "de/../../x", "/tmp/x", ".hidden", "de DE", "_de", "d\u{e9}"] {
        assert!(languages(&env(&[&format!("LANG={bad}")])).is_empty(), "{bad}");
    }
    assert!(languages(&[b"LANG=de\xff".as_slice(), b"\0"].concat()).is_empty());
    let long = format!("LANG={}", "a".repeat(65));
    assert!(languages(&env(&[&long])).is_empty());
}

#[test]
fn candidates_are_gettexts_names_most_specific_first() {
    assert_eq!(candidates("de_DE.UTF-8"), ["de_DE.UTF-8", "de_DE", "de"]);
    assert_eq!(candidates("sr_RS.UTF-8@latin"), ["sr_RS.UTF-8@latin", "sr_RS@latin", "sr@latin", "sr_RS.UTF-8", "sr_RS", "sr"]);
    assert_eq!(candidates("ca@valencia"), ["ca@valencia", "ca"]);
    assert_eq!(candidates("pt_BR"), ["pt_BR", "pt"]);
    assert_eq!(candidates("fr"), ["fr"]);
}

fn catalog(root: &Path, lang: &str, menu: &str) {
    let dir = root.join(lang).join("LC_MESSAGES");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("gtk30.mo"), mo(&[(b"Menu", menu.as_bytes())], false)).unwrap();
}

#[test]
fn names_are_english_and_each_languages_first_catalog() {
    let (packs, share) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // The language pack's de is found before the shared one; pt_BR before pt.
    catalog(packs.path(), "de", "Menü");
    catalog(share.path(), "de", "Menue");
    catalog(share.path(), "pt_BR", "Menu BR");
    catalog(share.path(), "pt", "Menu PT");
    // Untranslated (as en_GB is): GTK shows English, already listed.
    catalog(share.path(), "en_GB", "Menu");
    let dirs = [packs.path(), share.path()];
    let langs = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(names_for(&langs(&["de_DE.UTF-8"]), &dirs), ["Menu", "Menü"]);
    assert_eq!(names_for(&langs(&["pt_BR.UTF-8", "de"]), &dirs), ["Menu", "Menu BR", "Menü"]);
    assert_eq!(names_for(&langs(&["en_GB.UTF-8", "fi_FI"]), &dirs), ["Menu"]);
    assert_eq!(names_for(&[], &dirs), ["Menu"]);
}

#[test]
fn an_app_whose_environment_cannot_be_read_gets_english() {
    // No such process: pid 0 has no /proc entry.
    assert_eq!(crate::atspi::gtk3::default_names(0), ["Menu"]);
    // This process, run with LANG=C.UTF-8 or no catalog: English at least.
    assert_eq!(crate::atspi::gtk3::default_names(std::process::id())[0], "Menu");
}
