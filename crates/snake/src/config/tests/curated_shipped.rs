//! The shipped curated menus in the configs repo ($EFNY_CONFIGS_DIR, else
//! `configs` beside this repository): every one is format 2 and loads, and
//! the conversion of the legacy Chrome config, once shipped and kept here
//! as the sample of a whole one, lost nothing. These fail,
//! never skip, when the configs repo is missing (K1-9).

use std::path::Path;

use super::{chrome_dir, configs_dir, menus, LEGACY_CHROME};
use crate::config::curated::{find_curated, find_display_name, load, Format, MenuDirs};
use crate::config::display_name::parse_names;
use crate::menu::{Item, MenuRole};

/// The curated menu files shipped in configs/menus (not names.json).
fn shipped_files() -> Vec<std::path::PathBuf> {
    let dir = configs_dir().join("menus");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter(|p| !p.file_stem().unwrap().eq_ignore_ascii_case("names"))
        .collect();
    files.sort();
    files
}

/// The item with its top-level role tag removed, for comparing with an
/// untagged legacy menu.
fn untagged(mut item: Item) -> Item {
    item.role = None;
    item
}

#[test]
fn every_shipped_menu_loads_as_format_2() {
    let files = shipped_files();
    for path in files.iter().chain([&chrome_dir().join("google-chrome.json")]) {
        let curated = load(path).unwrap_or_else(|e| panic!("{e}")).unwrap_or_else(|| panic!("{} holds no menus", path.display()));
        assert_eq!(curated.format, Format::V2, "{} is not converted to format 2", path.display());
        assert!(curated.menus.iter().all(|m| m.role.is_some()));
    }
}

#[test]
fn chrome_converted_to_format_2_equals_its_legacy_original_item_for_item() {
    let path = chrome_dir().join("google-chrome.json");
    let converted = load(&path).unwrap().unwrap().menus;
    let legacy = menus(LEGACY_CHROME);
    assert_eq!(converted.len(), legacy.len());
    for (new, old) in converted.iter().zip(&legacy) {
        assert_eq!(new.children.len(), old.children.len(), "menu {}", old.label);
        for (n, o) in new.children.iter().zip(&old.children) {
            assert_eq!(n, o, "in menu {}", old.label);
        }
    }
    let converted: Vec<Item> = converted.into_iter().map(untagged).collect();
    assert_eq!(converted, legacy);
}

#[test]
fn chrome_menus_carry_their_roles() {
    let path = chrome_dir().join("google-chrome.json");
    let menus = load(&path).unwrap().unwrap().menus;
    let tags: Vec<(&str, MenuRole)> = menus.iter().map(|m| (m.label.as_str(), m.role.unwrap())).collect();
    use MenuRole::*;
    assert_eq!(
        tags,
        [("File", File), ("Edit", Edit), ("View", View), ("History", Own), ("Bookmarks", Own), ("Tab", Own), ("Help", Help)]
    );
}

#[test]
fn a_shipped_directory_serves_chrome_by_its_app_id_and_names() {
    let dirs = MenuDirs { user: None, shipped: Some(chrome_dir()) };
    let found = find_curated("google-chrome", Some("Chrome"), &dirs);
    assert!(found.errors.is_empty(), "{:?}", found.errors);
    assert_eq!(found.curated.unwrap().format, Format::V2);
    // Chrome gives its own menu now (crates/hauk), which a shipped file
    // would hide; its name is still shipped.
    let dirs = MenuDirs { user: None, shipped: Some(configs_dir().join("menus")) };
    assert!(find_curated("google-chrome", Some("Chrome"), &dirs).curated.is_none());
    assert_eq!(find_display_name("google-chrome", &dirs).as_deref(), Some("Chrome"));
    // names.json lists only real renames: Files takes its (localized)
    // .desktop Name, so the shipped file must not override it (B1-15).
    assert_eq!(find_display_name("org.gnome.Nautilus", &dirs), None);
}

#[test]
fn the_format_documents_examples_load() {
    // FORMAT.md's examples, format 2, names.json, then legacy, must load
    // as written: a reader copies them (M1-3: the example's target was
    // GVariant text).
    let doc = std::fs::read_to_string(configs_dir().join("menus/FORMAT.md")).unwrap();
    let blocks: Vec<&str> = doc.split("```json\n").skip(1).map(|b| b.split("```").next().unwrap()).collect();
    assert_eq!(blocks.len(), 3, "FORMAT.md's json examples");
    let loaded: Vec<Format> = [blocks[0], blocks[2]].iter().map(|b| super::curated(b).format).collect();
    assert_eq!(loaded, [Format::V2, Format::Legacy]);
    let names = parse_names(blocks[1], Path::new("names.json")).unwrap().expect("names");
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(blocks[1].contains("\"format\": 1"), "the names.json example is format 1");
}
