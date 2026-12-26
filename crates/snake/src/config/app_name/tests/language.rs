use std::collections::HashMap;

use super::{put, vars};
use crate::config::app_name::language::*;

fn no_aliases() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn glib_variants_most_specific_first() {
    let all = [
        "de_DE.UTF-8@euro",
        "de_DE@euro",
        "de.UTF-8@euro",
        "de@euro",
        "de_DE.UTF-8",
        "de_DE",
        "de.UTF-8",
        "de",
    ];
    assert_eq!(glib_locale_variants("de_DE.UTF-8@euro"), all);
    assert_eq!(
        glib_locale_variants("sr_RS@latin"),
        ["sr_RS@latin", "sr@latin", "sr_RS", "sr"]
    );
    assert_eq!(glib_locale_variants("de_DE"), ["de_DE", "de"]);
    assert_eq!(glib_locale_variants("de.UTF-8"), ["de.UTF-8", "de"]);
    assert_eq!(glib_locale_variants("de"), ["de"]);
    assert_eq!(glib_locale_variants("C"), ["C"]);
    assert_eq!(glib_locale_variants(""), [""]);
    assert_eq!(glib_locale_variants("_DE"), ["_DE", ""]);
    let odd = ["de_.@", "de_@", "de.@", "de@", "de_.", "de_", "de.", "de"];
    assert_eq!(
        glib_locale_variants("de_.@"),
        odd,
        "empty parts keep their separators"
    );
}

#[test]
fn glib_language_names_take_the_first_variable_set() {
    let names = |p: &[(&str, &str)]| glib_language_names(&vars(p), &no_aliases());
    assert_eq!(names(&[]), ["C", "C"], "GLib's own list for no locale");
    assert_eq!(
        names(&[("LANG", "de_DE.UTF-8")]),
        ["de_DE.UTF-8", "de_DE", "de.UTF-8", "de", "C"]
    );
    assert_eq!(
        names(&[("LANG", "de_DE"), ("LC_MESSAGES", "fr_FR")]),
        ["fr_FR", "fr", "C"]
    );
    assert_eq!(
        names(&[("LANG", "de"), ("LC_MESSAGES", "fr"), ("LC_ALL", "it")]),
        ["it", "C"]
    );
    assert_eq!(
        names(&[("LANG", "de"), ("LC_ALL", "it"), ("LANGUAGE", "pt_BR:es")]),
        ["pt_BR", "pt", "es", "C"]
    );
    // GLib reads LANGUAGE even under the C locale (gettext does not).
    assert_eq!(names(&[("LANG", "C"), ("LANGUAGE", "de")]), ["de", "C"]);
    // Empty counts as unset.
    assert_eq!(
        names(&[("LANGUAGE", ""), ("LC_ALL", ""), ("LANG", "fr")]),
        ["fr", "C"]
    );
    assert_eq!(
        names(&[("LANGUAGE", "de::fr")]),
        ["de", "", "fr", "C"],
        "as g_strsplit splits it"
    );
}

#[test]
fn glib_language_names_unalias_each_entry() {
    let aliases: HashMap<String, String> = [
        ("german", "deutsch"),
        ("deutsch", "de_DE.ISO-8859-1"),
        ("loop", "loop2"),
        ("loop2", "loop"),
    ]
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .into();
    let names = |p: &[(&str, &str)]| glib_language_names(&vars(p), &aliases);
    assert_eq!(
        names(&[("LANGUAGE", "german")]),
        ["de_DE.ISO-8859-1", "de_DE", "de.ISO-8859-1", "de", "C"]
    );
    assert_eq!(
        names(&[("LANGUAGE", "loop")]).len(),
        2,
        "an alias cycle ends"
    );
}

#[test]
fn aliases_are_read_as_glib_reads_them() {
    let dir = tempfile::TempDir::new().unwrap();
    let text =
        "# comment\n\nbokmal\tnb_NO.ISO-8859-1\nfrench  fr_FR.ISO-8859-1 trailing\nfrench de_DE\n\
                catalan:ca_ES.ISO-8859-1\nlonely\n  spaced   it_IT  \n";
    put(dir.path(), "locale.alias", text.as_bytes());
    let t = read_aliases(&dir.path().join("locale.alias"));
    assert_eq!(
        t.get("bokmal").map(String::as_str),
        Some("nb_NO.ISO-8859-1")
    );
    assert_eq!(
        t.get("french").map(String::as_str),
        Some("fr_FR.ISO-8859-1"),
        "the first entry wins"
    );
    assert_eq!(
        t.get("catalan").map(String::as_str),
        Some("ca_ES.ISO-8859-1")
    );
    assert_eq!(t.get("spaced").map(String::as_str), Some("it_IT"));
    assert!(!t.contains_key("lonely") && !t.contains_key("# comment"));
    assert!(read_aliases(&dir.path().join("missing")).is_empty());
}

#[test]
fn gettext_variants_in_glibc_order() {
    let full = [
        "de_DE.UTF-8@euro",
        "de_DE.utf8@euro",
        "de_DE@euro",
        "de.UTF-8@euro",
        "de.utf8@euro",
        "de@euro",
        "de_DE.UTF-8",
        "de_DE.utf8",
        "de_DE",
        "de.UTF-8",
        "de.utf8",
        "de",
    ];
    assert_eq!(gettext_variants("de_DE.UTF-8@euro"), full);
    assert_eq!(
        gettext_variants("de_DE.utf8"),
        ["de_DE.utf8", "de_DE", "de.utf8", "de"],
        "already normal"
    );
    assert_eq!(
        gettext_variants("de_DE.88591"),
        [
            "de_DE.88591",
            "de_DE.iso88591",
            "de_DE",
            "de.88591",
            "de.iso88591",
            "de"
        ]
    );
    assert_eq!(gettext_variants("sr@latin"), ["sr@latin", "sr"]);
    assert_eq!(gettext_variants("de_.@"), ["de"], "empty parts are dropped");
    assert!(
        gettext_variants("").is_empty() && gettext_variants("_DE").is_empty(),
        "no language"
    );
}

#[test]
fn gettext_languages_ignore_language_under_c() {
    let langs = |p: &[(&str, &str)]| gettext_languages(&vars(p), &no_aliases());
    assert!(langs(&[]).is_empty());
    assert!(langs(&[("LANG", "C"), ("LANGUAGE", "de")]).is_empty());
    assert!(langs(&[("LANG", "POSIX")]).is_empty());
    assert!(langs(&[("LANG", "de_DE"), ("LC_ALL", "C")]).is_empty());
    assert_eq!(langs(&[("LANG", "de_DE")]), ["de_DE", "de"]);
    assert_eq!(langs(&[("LANG", "de_DE"), ("LC_MESSAGES", "fr")]), ["fr"]);
    assert_eq!(
        langs(&[("LANG", "en_US"), ("LANGUAGE", "de:fr")]),
        ["de", "fr"]
    );
    assert_eq!(
        langs(&[("LANG", "en_US"), ("LANGUAGE", "de:C:fr")]),
        ["de"],
        "C ends the list"
    );
    assert_eq!(langs(&[("LANG", "en_US"), ("LANGUAGE", "::it")]), ["it"]);
}
