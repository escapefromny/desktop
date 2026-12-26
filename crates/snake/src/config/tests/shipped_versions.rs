//! The configs repo's names.json and border configs ($EFNY_CONFIGS_DIR,
//! else `configs` beside the code repo) state format 1 and load. These
//! fail, never skip, when the configs repo is missing (K1-9).

use serde_json::Value;

use super::configs_dir;
use crate::config::borders;
use crate::config::display_name::load_names;

/// The file's top-level `format`.
fn format_of(path: &std::path::Path) -> Option<u64> {
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::from_str::<Value>(&text)
        .unwrap()
        .get("format")?
        .as_u64()
}

#[test]
fn the_shipped_names_json_is_format_1_and_loads() {
    let menus = configs_dir().join("menus");
    assert_eq!(format_of(&menus.join("names.json")), Some(1));
    let names = load_names(&menus)
        .unwrap_or_else(|e| panic!("{e}"))
        .expect("names");
    assert_eq!(
        names.get("google-chrome").map(String::as_str),
        Some("Chrome")
    );
}

#[test]
fn every_shipped_border_config_is_format_1_and_loads() {
    let dir = configs_dir().join("borders");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    assert!(
        !files.is_empty(),
        "no shipped border configs in {}",
        dir.display()
    );
    for path in files {
        assert_eq!(format_of(&path), Some(1), "{}", path.display());
        let file = borders::load(&path).unwrap_or_else(|e| panic!("{e}"));
        assert!(file.is_some(), "{} does not load", path.display());
    }
}

#[test]
fn the_shipped_rustdesk_config_applies_to_its_window() {
    let file = borders::load(&configs_dir().join("borders/rustdesk.json"))
        .unwrap()
        .unwrap();
    let settings = file.settings("rustdesk", "rustdesk").expect("an entry");
    assert_eq!(settings.get("padding-top"), Some(&Value::from(4)));
}

#[test]
fn the_border_format_documents_examples_load() {
    // borders/FORMAT.md's examples, format 1 then unversioned, load as
    // written and give the rustdesk window its padding.
    let doc = std::fs::read_to_string(configs_dir().join("borders/FORMAT.md")).unwrap();
    let blocks: Vec<&str> = doc
        .split("```json\n")
        .skip(1)
        .map(|b| b.split("```").next().unwrap())
        .collect();
    assert_eq!(blocks.len(), 2, "FORMAT.md's json examples");
    for (block, format) in blocks.iter().zip([Some(1), None]) {
        let value: Value = serde_json::from_str(block).unwrap();
        assert_eq!(value.get("format").and_then(Value::as_u64), format);
        let file = borders::parse(block, std::path::Path::new("example.json"))
            .unwrap_or_else(|e| panic!("{e}"))
            .expect("loads");
        let settings = file.settings("rustdesk", "rustdesk").expect("an entry");
        assert_eq!(settings.get("padding-top"), Some(&Value::from(4)));
    }
}
