use std::path::Path;

use tempfile::TempDir;

use super::write_config;
use crate::config::curated::{find_display_name, MenuDirs};

/// The name `names.json` in `dir` alone gives `app_id`.
fn load_display_name(app_id: &str, dir: &Path) -> Option<String> {
    let dirs = MenuDirs {
        user: Some(dir.to_path_buf()),
        shipped: None,
    };
    find_display_name(app_id, &dirs)
}

// --- an unversioned names.json in one directory ---

#[test]
fn display_name_exact_match() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", r#"{ "google-chrome": "Chrome" }"#);
    assert_eq!(load_display_name("google-chrome", dir.path()).unwrap(), "Chrome");
}

#[test]
fn display_name_case_insensitive_key() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", r#"{ "Google-Chrome": "Chrome" }"#);
    assert_eq!(load_display_name("google-chrome", dir.path()).unwrap(), "Chrome");
}

#[test]
fn display_name_case_insensitive_input() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", r#"{ "google-chrome": "Chrome" }"#);
    assert_eq!(load_display_name("Google-Chrome", dir.path()).unwrap(), "Chrome");
}

#[test]
fn display_name_reverse_dns() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", r#"{ "org.gnome.Nautilus": "Files" }"#);
    assert_eq!(load_display_name("org.gnome.Nautilus", dir.path()).unwrap(), "Files");
}

#[test]
fn display_name_no_match() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", r#"{ "google-chrome": "Chrome" }"#);
    assert!(load_display_name("firefox", dir.path()).is_none());
}

#[test]
fn display_name_no_file() {
    let dir = TempDir::new().unwrap();
    assert!(load_display_name("google-chrome", dir.path()).is_none());
}

#[test]
fn display_name_malformed_json() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", "not json");
    assert!(load_display_name("google-chrome", dir.path()).is_none());
}

#[test]
fn display_name_empty_object() {
    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "names.json", "{}");
    assert!(load_display_name("google-chrome", dir.path()).is_none());
}

#[test]
fn display_name_multiple_entries() {
    let dir = TempDir::new().unwrap();
    write_config(
        dir.path(),
        "names.json",
        r#"{
            "google-chrome": "Chrome",
            "org.gnome.Nautilus": "Files",
            "org.gnome.TextEditor": "Text Editor"
        }"#,
    );
    assert_eq!(load_display_name("google-chrome", dir.path()).unwrap(), "Chrome");
    assert_eq!(load_display_name("org.gnome.Nautilus", dir.path()).unwrap(), "Files");
    assert_eq!(load_display_name("org.gnome.TextEditor", dir.path()).unwrap(), "Text Editor");
}
