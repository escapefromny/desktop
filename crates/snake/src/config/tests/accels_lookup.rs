//! Finding the table entry for an app's binary: the user's directory, then
//! the shipped one, by app id and build-id.

use std::fs;
use std::path::{Path, PathBuf};

use super::accels::table_with;
use crate::config::accels::{find, AccelDirs, Found};

fn dirs(root: &Path) -> AccelDirs {
    let (user, shipped) = (root.join("user"), root.join("shipped"));
    fs::create_dir_all(&user).unwrap();
    fs::create_dir_all(&shipped).unwrap();
    AccelDirs {
        user: Some(user),
        shipped: Some(shipped),
    }
}

fn write(dir: &Option<PathBuf>, name: &str, text: &str) -> PathBuf {
    let path = dir.as_ref().unwrap().join(name);
    fs::write(&path, text).unwrap();
    path
}

const W: &str = r#"{"action": "win.close", "accel": "<Primary>w"}"#;
const Q: &str = r#"{"action": "win.close", "accel": "<Primary>q"}"#;

fn used(found: &Found) -> Option<(&Path, &str)> {
    found
        .table
        .as_ref()
        .map(|(p, b)| (p.as_path(), b.accels[0].accel.as_str()))
}

#[test]
fn the_users_entry_wins_whole_over_the_shipped_one() {
    let tmp = tempfile::tempdir().unwrap();
    let d = dirs(tmp.path());
    let user = write(&d.user, "org.example.App.json", &table_with("ab", W));
    write(&d.shipped, "org.example.App.json", &table_with("ab", Q));
    let found = find("org.example.App", Some("ab"), &d);
    assert_eq!(used(&found), Some((user.as_path(), "<Primary>w")));
    assert!(found.errors.is_empty() && found.stale.is_empty());
    assert_eq!(
        found.describe(Some("ab")),
        format!(
            "{} (build-id ab, snake probe-accels 0.1.0 on 2026-12-08)",
            user.display()
        )
    );
}

#[test]
fn a_user_file_without_the_build_falls_through_to_the_shipped_one() {
    let tmp = tempfile::tempdir().unwrap();
    let d = dirs(tmp.path());
    let user = write(&d.user, "org.example.App.json", &table_with("cd", W));
    let shipped = write(&d.shipped, "org.example.App.json", &table_with("ab", Q));
    let found = find("org.example.App", Some("ab"), &d);
    assert_eq!(used(&found), Some((shipped.as_path(), "<Primary>q")));
    assert_eq!(found.stale, [user]);
}

#[test]
fn a_stale_or_missing_build_id_gives_no_table() {
    let tmp = tempfile::tempdir().unwrap();
    let d = dirs(tmp.path());
    let shipped = write(&d.shipped, "org.example.App.json", &table_with("ab", W));
    let stale = find("org.example.App", Some("abcd"), &d);
    assert_eq!(stale.table, None);
    assert_eq!(stale.stale, std::slice::from_ref(&shipped));
    assert_eq!(
        stale.describe(Some("abcd")),
        format!("none for build-id abcd (stale: {})", shipped.display())
    );
    let none = find("org.example.App", None, &d);
    assert_eq!(none.table, None);
    assert_eq!(none.describe(None), "none (the binary has no build-id)");
    let other = find("org.example.Other", Some("ab"), &d);
    assert_eq!(other, Found::default());
    assert_eq!(other.describe(Some("ab")), "none for build-id ab");
}

#[test]
fn a_file_that_cannot_be_used_is_reported_and_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let d = dirs(tmp.path());
    let bad = write(&d.user, "org.example.App.json", "{ not json");
    let shipped = write(&d.shipped, "org.example.App.json", &table_with("ab", Q));
    let found = find("org.example.App", Some("ab"), &d);
    assert_eq!(used(&found), Some((shipped.as_path(), "<Primary>q")));
    assert_eq!(found.errors.len(), 1);
    assert_eq!(found.errors[0].file, bad);
    // A file whose app id is another app's.
    let wrong = write(
        &d.user,
        "org.example.App.json",
        &table_with("ab", W).replace("org.example.App", "org.example.Else"),
    );
    let found = find("org.example.App", Some("ab"), &d);
    assert_eq!(used(&found), Some((shipped.as_path(), "<Primary>q")));
    assert_eq!(
        (found.errors[0].file.clone(), found.errors[0].at.as_str()),
        (wrong, "app_id")
    );
    assert!(
        found.errors[0]
            .to_string()
            .contains("names \"org.example.Else\", not the app \"org.example.App\""),
        "{}",
        found.errors[0]
    );
}

#[test]
fn the_file_name_is_the_app_id_in_any_case_and_nothing_else() {
    let tmp = tempfile::tempdir().unwrap();
    let d = dirs(tmp.path());
    let lower = write(
        &d.shipped,
        "ORG.EXAMPLE.APP.JSON",
        &table_with("ab", W).replace("org.example.App", "ORG.example.app"),
    );
    assert_eq!(
        used(&find("org.example.App", Some("AB"), &d)),
        Some((lower.as_path(), "<Primary>w"))
    );
    // Not the last segment or the display name, as curated menus allow.
    let tmp = tempfile::tempdir().unwrap();
    let d = dirs(tmp.path());
    write(&d.shipped, "app.json", &table_with("ab", W));
    write(&d.shipped, "org.example.App.txt", &table_with("ab", W));
    assert_eq!(find("org.example.App", Some("ab"), &d), Found::default());
}

#[test]
fn missing_directories_give_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let d = AccelDirs {
        user: Some(tmp.path().join("no")),
        shipped: None,
    };
    assert_eq!(find("org.example.App", Some("ab"), &d), Found::default());
    assert_eq!(
        find("org.example.App", Some("ab"), &AccelDirs::default()),
        Found::default()
    );
}
