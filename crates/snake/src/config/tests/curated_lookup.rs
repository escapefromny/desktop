//! Lookup: the user's directory before the shipped one, a user file wins
//! whole, the candidate matching of earlier snakes in each directory, and
//! names.json read user first.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::write_config;
use crate::config::curated::{find_curated, find_display_name, Format, Lookup, MenuDirs, SHIPPED_MENUS_DIR};

const V2_SHIPPED: &str = r#"{"format": 2, "menus": [
    {"role": "file", "label": "File", "items": [{"label": "Shipped New", "accel": "<Primary>n"}]},
    {"role": "help", "label": "Help", "items": [{"label": "Shipped Help", "accel": "F1"}]}]}"#;
const V2_USER: &str = r#"{"format": 2, "menus": [
    {"role": "file", "label": "File", "items": [{"label": "User New", "accel": "<Primary>n"}]}]}"#;
const LEGACY_USER: &str = r#"{"defaults": {"File": [{"label": "Legacy New", "accel": "<Primary>n"}]}}"#;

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
        Dirs { _tmp: tmp, user, shipped }
    }

    fn both(&self) -> MenuDirs {
        MenuDirs { user: Some(self.user.clone()), shipped: Some(self.shipped.clone()) }
    }
}

/// Every leaf label of the winning menu set, in order.
fn labels(lookup: &Lookup) -> Vec<String> {
    let menus = &lookup.curated.as_ref().expect("a curated menu").menus;
    menus.iter().flat_map(|m| m.children.iter().map(|c| c.label.clone())).collect()
}

fn winner(lookup: &Lookup) -> &Path {
    &lookup.curated.as_ref().unwrap().path
}

#[test]
fn a_user_file_wins_whole_over_the_shipped_one() {
    let d = Dirs::new();
    write_config(&d.shipped, "org.example.App.json", V2_SHIPPED);
    write_config(&d.user, "org.example.App.json", V2_USER);
    let found = find_curated("org.example.App", None, &d.both());
    // Nothing of the shipped file, not even its Help menu.
    assert_eq!(labels(&found), ["User New"]);
    assert_eq!(winner(&found), d.user.join("org.example.App.json"));
    assert!(found.errors.is_empty());
}

#[test]
fn the_shipped_file_is_used_when_the_user_has_none() {
    let d = Dirs::new();
    write_config(&d.shipped, "org.example.App.json", V2_SHIPPED);
    write_config(&d.user, "org.example.Other.json", V2_USER);
    assert_eq!(labels(&find_curated("org.example.App", None, &d.both())), ["Shipped New", "Shipped Help"]);
    // No user directory at all, or one that does not exist.
    let none = MenuDirs { user: None, shipped: Some(d.shipped.clone()) };
    assert_eq!(labels(&find_curated("org.example.App", None, &none)), ["Shipped New", "Shipped Help"]);
    let gone = MenuDirs { user: Some(d.user.join("missing")), shipped: Some(d.shipped.clone()) };
    assert_eq!(labels(&find_curated("org.example.App", None, &gone)), ["Shipped New", "Shipped Help"]);
}

#[test]
fn no_file_anywhere_is_no_menu_and_no_error() {
    let d = Dirs::new();
    assert_eq!(find_curated("org.example.App", Some("App"), &d.both()), Lookup::default());
    assert_eq!(find_curated("org.example.App", None, &MenuDirs::default()), Lookup::default());
}

#[test]
fn the_user_directory_wins_even_by_a_weaker_candidate() {
    // The user's file matches by display name only; the shipped one by the
    // full app id. Directories come first, candidates second.
    let d = Dirs::new();
    write_config(&d.shipped, "org.example.App.json", V2_SHIPPED);
    write_config(&d.user, "My App.json", V2_USER);
    let found = find_curated("org.example.App", Some("My App"), &d.both());
    assert_eq!(winner(&found), d.user.join("My App.json"));
}

#[test]
fn candidates_match_as_before_in_each_directory() {
    let d = Dirs::new();
    let dirs = MenuDirs { user: None, shipped: Some(d.shipped.clone()) };
    write_config(&d.shipped, "My App.json", V2_USER);
    assert_eq!(winner(&find_curated("org.example.App", Some("my app"), &dirs)), d.shipped.join("My App.json"));
    write_config(&d.shipped, "APP.json", V2_USER);
    assert_eq!(winner(&find_curated("org.example.App", Some("My App"), &dirs)), d.shipped.join("APP.json"));
    write_config(&d.shipped, "Org.Example.App.json", V2_USER);
    assert_eq!(winner(&find_curated("org.example.app", Some("My App"), &dirs)), d.shipped.join("Org.Example.App.json"));
    // names.json is never a menu file.
    write_config(&d.shipped, "names.json", r#"{"names": "x"}"#);
    assert!(find_curated("names", None, &dirs).curated.is_none());
}

#[test]
fn a_malformed_user_file_is_reported_and_the_shipped_one_used() {
    let d = Dirs::new();
    write_config(&d.shipped, "org.example.App.json", V2_SHIPPED);
    write_config(&d.user, "org.example.App.json", r#"{"format": 2, "menus": [{"role": "tools"}]}"#);
    let found = find_curated("org.example.App", None, &d.both());
    assert_eq!(labels(&found), ["Shipped New", "Shipped Help"]);
    assert_eq!(found.errors.len(), 1);
    assert_eq!(found.errors[0].file, d.user.join("org.example.App.json"));
    assert_eq!(found.errors[0].at, "menus[0].role");
}

#[test]
fn a_malformed_file_with_nothing_behind_it_is_no_menu_with_the_error() {
    let d = Dirs::new();
    write_config(&d.user, "org.example.App.json", "{ not json");
    let found = find_curated("org.example.App", None, &d.both());
    assert!(found.curated.is_none());
    assert_eq!(found.errors.len(), 1);
    // Both broken: both reported, user first.
    write_config(&d.shipped, "org.example.App.json", "[]");
    let found = find_curated("org.example.App", None, &d.both());
    assert!(found.curated.is_none());
    let files: Vec<_> = found.errors.iter().map(|e| e.file.clone()).collect();
    assert_eq!(files, [d.user.join("org.example.App.json"), d.shipped.join("org.example.App.json")]);
}

#[test]
fn an_empty_legacy_user_file_falls_through_to_the_shipped_one() {
    let d = Dirs::new();
    write_config(&d.shipped, "org.example.App.json", V2_SHIPPED);
    write_config(&d.user, "org.example.App.json", r#"{"defaults": {}}"#);
    let found = find_curated("org.example.App", None, &d.both());
    assert_eq!(labels(&found), ["Shipped New", "Shipped Help"]);
    assert!(found.errors.is_empty());
}

#[test]
fn a_legacy_user_file_wins_over_a_v2_shipped_one() {
    let d = Dirs::new();
    write_config(&d.shipped, "org.example.App.json", V2_SHIPPED);
    write_config(&d.user, "App.json", LEGACY_USER);
    let found = find_curated("org.example.App", None, &d.both());
    assert_eq!(found.curated.as_ref().unwrap().format, Format::Legacy);
    assert_eq!(labels(&found), ["Legacy New"]);
}

#[test]
fn display_names_come_from_the_users_names_then_the_shipped_ones() {
    let d = Dirs::new();
    write_config(&d.shipped, "names.json", r#"{"org.example.App": "Shipped App", "org.example.Other": "Other"}"#);
    write_config(&d.user, "names.json", r#"{"ORG.EXAMPLE.APP": "My App"}"#);
    assert_eq!(find_display_name("org.example.App", &d.both()).as_deref(), Some("My App"));
    assert_eq!(find_display_name("org.example.Other", &d.both()).as_deref(), Some("Other"));
    assert_eq!(find_display_name("org.example.None", &d.both()), None);
    // A malformed user names.json counts as naming nothing.
    write_config(&d.user, "names.json", "{");
    assert_eq!(find_display_name("org.example.App", &d.both()).as_deref(), Some("Shipped App"));
    assert_eq!(find_display_name("org.example.App", &MenuDirs::default()), None);
}

#[test]
fn the_standard_directories() {
    let dirs = MenuDirs::standard();
    assert_eq!(dirs.shipped.as_deref(), Some(Path::new(SHIPPED_MENUS_DIR)));
    assert_eq!(SHIPPED_MENUS_DIR, "/usr/share/escapefromny/menus");
    if let Some(user) = dirs.user {
        assert!(user.ends_with(".config/escapefromny/menus"), "{}", user.display());
    }
}
