//! The `DisplayNames` map (B1-17): the user's `names.json` over the shipped
//! one, keyed by the lowercased app id, and its refresh.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::DisplayNames;
use crate::config::curated::{display_names, find_display_name, read_display_names, MenuDirs};

struct Dirs {
    _tmp: TempDir,
    user: PathBuf,
    shipped: PathBuf,
}

impl Dirs {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let (user, shipped) = (tmp.path().join("user"), tmp.path().join("shipped"));
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&shipped).unwrap();
        Dirs {
            _tmp: tmp,
            user,
            shipped,
        }
    }

    fn both(&self) -> MenuDirs {
        MenuDirs {
            user: Some(self.user.clone()),
            shipped: Some(self.shipped.clone()),
        }
    }
}

fn names(dir: &Path, json: &str) {
    std::fs::write(dir.join("names.json"), json).unwrap();
}

fn map(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn the_users_entries_win_over_the_shipped_ones_and_keys_are_lowercased() {
    let d = Dirs::new();
    names(
        &d.shipped,
        r#"{"google-chrome": "Chrome", "com.carriez.flutter_hbb": "RustDesk", "org.example.App": "Shipped"}"#,
    );
    names(
        &d.user,
        r#"{"ORG.EXAMPLE.APP": "Mine", "org.example.Only": "User Only"}"#,
    );
    assert_eq!(
        display_names(&d.both()),
        map(&[
            ("com.carriez.flutter_hbb", "RustDesk"),
            ("google-chrome", "Chrome"),
            ("org.example.app", "Mine"),
            ("org.example.only", "User Only"),
        ])
    );
}

#[test]
fn a_missing_or_malformed_file_names_nothing() {
    let d = Dirs::new();
    assert_eq!(display_names(&d.both()), map(&[]), "no files");
    assert_eq!(
        display_names(&MenuDirs::default()),
        map(&[]),
        "no directories"
    );
    names(&d.shipped, r#"{"google-chrome": "Chrome"}"#);
    names(&d.user, "{");
    assert_eq!(
        display_names(&d.both()),
        map(&[("google-chrome", "Chrome")]),
        "malformed user file"
    );
    names(&d.user, r#"["not", "a", "map"]"#);
    assert_eq!(
        display_names(&d.both()),
        map(&[("google-chrome", "Chrome")]),
        "user file of the wrong shape"
    );
    names(&d.user, r#"{"a": 1}"#);
    assert_eq!(
        display_names(&d.both()),
        map(&[("google-chrome", "Chrome")]),
        "a non-string name"
    );
    names(&d.shipped, "not json");
    assert_eq!(display_names(&d.both()), map(&[]), "both malformed");
    std::fs::remove_file(d.user.join("names.json")).unwrap();
    std::fs::create_dir(d.user.join("names.json")).unwrap();
    assert_eq!(display_names(&d.both()), map(&[]), "names.json a directory");
}

#[test]
fn keys_of_one_file_that_differ_only_in_case_give_the_first_in_byte_order() {
    let d = Dirs::new();
    names(
        &d.user,
        r#"{"org.example.app": "Lower", "ORG.EXAMPLE.APP": "Upper"}"#,
    );
    assert_eq!(
        display_names(&d.both()),
        map(&[("org.example.app", "Upper")])
    );
    assert_eq!(
        find_display_name("Org.Example.App", &d.both()).as_deref(),
        Some("Upper")
    );
}

#[test]
fn the_name_snake_uses_is_the_maps_entry_for_the_app() {
    let d = Dirs::new();
    names(
        &d.shipped,
        r#"{"google-chrome": "Chrome", "org.example.App": "Shipped"}"#,
    );
    names(&d.user, r#"{"org.example.app": "Mine"}"#);
    let all = display_names(&d.both());
    for id in [
        "Google-chrome",
        "google-chrome",
        "org.example.App",
        "ORG.EXAMPLE.APP",
        "nope",
    ] {
        assert_eq!(
            find_display_name(id, &d.both()),
            all.get(&id.to_lowercase()).cloned(),
            "{id}"
        );
    }
}

#[test]
fn refresh_keeps_the_new_map_and_says_whether_it_changed() {
    let d = Dirs::new();
    names(&d.shipped, r#"{"google-chrome": "Chrome"}"#);
    let held = DisplayNames::read(&d.both());
    assert_eq!(held.get(), map(&[("google-chrome", "Chrome")]));
    assert!(!held.refresh(&d.both()), "unchanged files: no change");

    names(&d.user, r#"{"google-chrome": "Browser"}"#);
    assert!(held.refresh(&d.both()), "a user entry over a shipped one");
    assert_eq!(held.get(), map(&[("google-chrome", "Browser")]));
    assert!(!held.refresh(&d.both()));

    // Rewritten with the same entries (another spelling): no change.
    names(&d.user, r#"{ "GOOGLE-CHROME" : "Browser" }"#);
    assert!(
        !held.refresh(&d.both()),
        "the same map, written differently"
    );

    names(&d.user, "{");
    assert!(
        held.refresh(&d.both()),
        "a broken user file falls back to the shipped entries"
    );
    assert_eq!(held.get(), map(&[("google-chrome", "Chrome")]));

    std::fs::remove_file(d.shipped.join("names.json")).unwrap();
    assert!(held.refresh(&d.both()), "the shipped file removed");
    assert_eq!(held.get(), map(&[]));
}

#[test]
fn the_default_holds_no_names() {
    assert_eq!(DisplayNames::default().get(), map(&[]));
}

#[test]
fn format_1_files_and_unversioned_ones_merge_alike() {
    let d = Dirs::new();
    names(
        &d.shipped,
        r#"{"format": 1, "names": {"google-chrome": "Chrome", "org.example.App": "Shipped"}}"#,
    );
    names(&d.user, r#"{"org.example.app": "Mine"}"#);
    let (all, errors) = read_display_names(&d.both());
    assert_eq!(
        all,
        map(&[("google-chrome", "Chrome"), ("org.example.app", "Mine")])
    );
    assert!(errors.is_empty(), "{errors:?}");
    names(
        &d.user,
        r#"{"format": 1, "names": {"Google-Chrome": "Browser"}}"#,
    );
    names(&d.shipped, r#"{"org.example.App": "Shipped"}"#);
    assert_eq!(
        display_names(&d.both()),
        map(&[("google-chrome", "Browser"), ("org.example.app", "Shipped")])
    );
}

#[test]
fn a_file_that_cannot_be_used_names_nothing_and_is_reported() {
    let d = Dirs::new();
    names(&d.shipped, r#"{"google-chrome": "Chrome"}"#);
    // One bad entry: none of the file's other entries count either.
    names(
        &d.user,
        r#"{"format": 1, "names": {"org.example.app": "Mine", "google-chrome": 7}}"#,
    );
    let (all, errors) = read_display_names(&d.both());
    assert_eq!(all, map(&[("google-chrome", "Chrome")]));
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].to_string().starts_with(&format!(
            "{}: at names.google-chrome: ",
            d.user.join("names.json").display()
        )),
        "{}",
        errors[0]
    );
    names(
        &d.user,
        r#"{"format": 2, "names": {"org.example.app": "Mine"}}"#,
    );
    names(&d.shipped, r#"{"format": 0, "names": {}}"#);
    let (all, errors) = read_display_names(&d.both());
    assert_eq!(all, map(&[]));
    let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(
        shown,
        [
            format!(
                "{}: at format: unsupported format 2: this snake reads format 1",
                d.user.join("names.json").display()
            ),
            format!(
                "{}: at format: unsupported format 0: this snake reads format 1",
                d.shipped.join("names.json").display()
            ),
        ],
        "user first, then shipped"
    );
}

#[test]
fn refresh_keeps_the_files_that_cannot_be_used() {
    let d = Dirs::new();
    names(&d.user, r#"{"format": 3, "names": {}}"#);
    let held = DisplayNames::read(&d.both());
    assert_eq!(held.errors().len(), 1);
    // The map did not change (empty before and after): no PropertiesChanged.
    assert!(!held.refresh(&d.both()));
    names(&d.user, r#"{"format": 1, "names": {}}"#);
    assert!(!held.refresh(&d.both()), "fixed, still naming nothing");
    assert!(held.errors().is_empty());
    names(&d.user, r#"{"format": 1, "names": {"a": "A"}}"#);
    assert!(held.refresh(&d.both()));
    assert_eq!(held.get(), map(&[("a", "A")]));
}
