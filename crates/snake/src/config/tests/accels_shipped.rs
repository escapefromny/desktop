//! The accelerator tables in the configs repo ($EFNY_CONFIGS_DIR, else
//! `configs` beside this repository): the format document's example loads,
//! and every shipped table loads and is named for its app (none shipped is
//! fine). These fail, never skip, when the configs repo is missing (K1-9).

use std::path::PathBuf;

use super::configs_dir;
use crate::config::accels::{load, parse};

fn accels_dir() -> PathBuf {
    let dir = configs_dir().join("accels");
    assert!(
        dir.join("FORMAT.md").is_file(),
        "{} has no FORMAT.md",
        dir.display()
    );
    dir
}

#[test]
fn every_shipped_table_loads_and_is_named_for_its_app() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(accels_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    // Zero files is a valid state: tables are data added app by app.
    for path in &files {
        let table = load(path).unwrap_or_else(|e| panic!("{e}"));
        let stem = path.file_stem().unwrap().to_str().unwrap();
        assert!(
            table.app_id.eq_ignore_ascii_case(stem),
            "{} names {}",
            path.display(),
            table.app_id
        );
    }
    // Nothing else lives there but the format document.
    for e in std::fs::read_dir(accels_dir()).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        assert!(
            name == "FORMAT.md" || name.ends_with(".json"),
            "unexpected {}",
            p.display()
        );
    }
}

#[test]
fn the_format_documents_example_loads() {
    let doc = std::fs::read_to_string(accels_dir().join("FORMAT.md")).unwrap();
    let blocks: Vec<&str> = doc
        .split("```json\n")
        .skip(1)
        .map(|b| b.split("```").next().unwrap())
        .collect();
    assert_eq!(blocks.len(), 1, "FORMAT.md's json examples");
    let table =
        parse(blocks[0], std::path::Path::new("FORMAT.md")).unwrap_or_else(|e| panic!("{e}"));
    assert!(!table.builds.is_empty() && !table.builds[0].accels.is_empty());
}
