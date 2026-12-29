mod accels;
mod accels_lookup;
mod accels_shipped;
mod borders;
mod borders_format;
mod borders_lookup;
mod borders_merge;
mod curated_errors;
mod curated_legacy;
mod curated_lookup;
mod curated_shipped;
mod curated_v2;
mod display_name;
mod menus;
mod names_format;
mod resolve;
mod shipped_versions;

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::curated::{parse, Curated, LoadError};
use crate::menu::Item;

/// Helper: write a config file into a temp directory.
fn write_config(dir: &Path, filename: &str, content: &str) {
    fs::write(dir.join(filename), content).unwrap();
}

/// Helper: parse a returned JSON string into a serde_json::Value::Object.
fn parse_obj(s: &str) -> serde_json::Map<String, serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(s).unwrap();
    v.as_object().unwrap().clone()
}

/// The legacy Chrome config as it was before M1 converted it to format 2.
pub(crate) const LEGACY_CHROME: &str = include_str!("../../../tests/fixtures/menus/google-chrome.legacy.json");

#[path = "../../../../../tools/configs_dir.rs"]
mod efny_configs;

/// Where the menus once shipped for Chrome are.
pub(crate) fn chrome_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/menus")
}

/// The configs repo: `$EFNY_CONFIGS_DIR`, else `configs` beside the code
/// repo (`tools/configs_dir.rs`). Fails loudly, naming the variable, when
/// it is not there (K1-9): a test that reads the shipped configs must never
/// pass by skipping.
pub(crate) fn configs_dir() -> PathBuf {
    efny_configs::configs_dir("menus")
}

/// Parses a curated file's text that must load.
pub(crate) fn curated(text: &str) -> Curated {
    parse(text, Path::new("test.json")).unwrap().expect("a menu")
}

/// The menus of a curated file's text that must load.
pub(crate) fn menus(text: &str) -> Vec<Item> {
    curated(text).menus
}

/// The error a curated file's text must fail with.
fn load_error(text: &str) -> LoadError {
    parse(text, Path::new("test.json")).expect_err("an error")
}
