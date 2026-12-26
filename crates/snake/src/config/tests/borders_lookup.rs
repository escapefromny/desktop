//! Where border configs are read: the user's directory, then the shipped
//! one; the first file with an entry for the window wins whole. And the
//! display name the file lookup uses, from either `names.json`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;

use crate::config::borders::{
    border_config, find_border, BorderDirs, SHIPPED_BORDERS_DIR, SHIPPED_ENV,
};
use crate::config::curated::MenuDirs;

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

    fn both(&self) -> BorderDirs {
        BorderDirs {
            user: Some(self.user.clone()),
            shipped: Some(self.shipped.clone()),
        }
    }
}

fn put(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

fn v1(app: &str, class: &str, width: u32) -> String {
    format!(r#"{{"format": 1, "apps": {{"{app}": {{"{class}": {{"border-width": {width}}}}}}}}}"#)
}

/// The settings found for `org.example.Viewer`/`viewer`, and the winner.
fn found(dirs: &BorderDirs) -> (Value, Option<PathBuf>) {
    let f = find_border("org.example.Viewer", "viewer", None, dirs);
    let path = f.settings.as_ref().map(|(p, _)| p.clone());
    (serde_json::from_str(&f.to_json()).unwrap(), path)
}

#[test]
fn neither_directory_has_a_file() {
    let d = Dirs::new();
    assert_eq!(found(&d.both()), (json!({}), None));
    assert_eq!(
        found(&BorderDirs::default()),
        (json!({}), None),
        "no directories"
    );
    let missing = BorderDirs {
        user: Some(d.user.join("nope")),
        shipped: Some(d.shipped.join("nope")),
    };
    assert_eq!(
        found(&missing),
        (json!({}), None),
        "directories that do not exist"
    );
}

#[test]
fn only_the_users_file() {
    let d = Dirs::new();
    put(
        &d.user,
        "org.example.Viewer.json",
        &v1("org.example.Viewer", "viewer", 3),
    );
    assert_eq!(
        found(&d.both()),
        (
            json!({"border-width": 3}),
            Some(d.user.join("org.example.Viewer.json"))
        )
    );
}

#[test]
fn only_the_shipped_file() {
    let d = Dirs::new();
    put(
        &d.shipped,
        "viewer.json",
        &v1("org.example.Viewer", "viewer", 4),
    );
    assert_eq!(
        found(&d.both()),
        (
            json!({"border-width": 4}),
            Some(d.shipped.join("viewer.json"))
        )
    );
    let shipped_only = BorderDirs {
        user: None,
        shipped: Some(d.shipped.clone()),
    };
    assert_eq!(
        found(&shipped_only).0,
        json!({"border-width": 4}),
        "no home"
    );
}

#[test]
fn both_the_users_file_wins_whole() {
    let d = Dirs::new();
    put(
        &d.shipped,
        "viewer.json",
        r#"{"format": 1, "defaults": {"padding-top": 9}, "apps": {"org.example.Viewer": {"viewer": {"border-width": 4}}}}"#,
    );
    put(
        &d.user,
        "Viewer.json",
        &v1("org.example.Viewer", "viewer", 3),
    );
    // Nothing of the shipped file (its defaults included) is merged in.
    assert_eq!(
        found(&d.both()),
        (json!({"border-width": 3}), Some(d.user.join("Viewer.json")))
    );
}

#[test]
fn a_users_file_without_an_entry_for_the_window_does_not_hide_the_shipped_one() {
    let d = Dirs::new();
    put(
        &d.shipped,
        "viewer.json",
        &v1("org.example.Viewer", "viewer", 4),
    );
    put(
        &d.user,
        "viewer.json",
        &v1("org.example.Viewer", "other-window", 3),
    );
    assert_eq!(found(&d.both()).0, json!({"border-width": 4}));
    // Unversioned too.
    put(
        &d.user,
        "viewer.json",
        r#"{"defaults": {"border-width": 1}}"#,
    );
    assert_eq!(found(&d.both()).0, json!({"border-width": 4}));
}

#[test]
fn a_users_file_that_cannot_be_used_is_reported_and_the_shipped_one_used() {
    let d = Dirs::new();
    put(
        &d.shipped,
        "viewer.json",
        &v1("org.example.Viewer", "viewer", 4),
    );
    put(
        &d.user,
        "viewer.json",
        r#"{"format": 2, "apps": {"org.example.Viewer": {"viewer": {"border-width": 3}}}}"#,
    );
    let f = find_border("org.example.Viewer", "viewer", None, &d.both());
    assert_eq!(f.to_json(), r#"{"border-width":4}"#);
    assert_eq!(f.errors.len(), 1);
    assert_eq!(
        f.errors[0].to_string(),
        format!(
            "{}: at format: unsupported format 2: this snake reads format 1",
            d.user.join("viewer.json").display()
        )
    );
    // An unversioned file that does not parse counts as no file, silently.
    put(&d.user, "viewer.json", "{");
    let f = find_border("org.example.Viewer", "viewer", None, &d.both());
    assert_eq!(
        (f.to_json().as_str(), f.errors.len()),
        (r#"{"border-width":4}"#, 0)
    );
}

#[test]
fn a_shipped_file_that_cannot_be_used_is_reported() {
    let d = Dirs::new();
    put(
        &d.shipped,
        "viewer.json",
        r#"{"format": 1, "apps": {"org.example.Viewer": 1}}"#,
    );
    let f = find_border("org.example.Viewer", "viewer", None, &d.both());
    assert_eq!((f.to_json().as_str(), f.errors.len()), ("{}", 1));
}

#[test]
fn the_display_name_comes_from_either_names_json() {
    let d = Dirs::new();
    let (menus_user, menus_shipped) = (d.user.join("menus"), d.shipped.join("menus"));
    std::fs::create_dir_all(&menus_user).unwrap();
    std::fs::create_dir_all(&menus_shipped).unwrap();
    let menus = MenuDirs {
        user: Some(menus_user.clone()),
        shipped: Some(menus_shipped.clone()),
    };
    // Found only by its display name; keyed by the app id.
    put(
        &d.shipped,
        "Image Viewer.json",
        &v1("com.example.iv", "iv", 6),
    );
    put(&d.user, "My Viewer.json", &v1("com.example.iv", "iv", 7));
    let json = |m: &MenuDirs| border_config("com.example.iv", "iv", m, &d.both()).to_json();
    assert_eq!(json(&menus), "{}", "no names.json");
    put(
        &menus_shipped,
        "names.json",
        r#"{"format": 1, "names": {"com.example.iv": "Image Viewer"}}"#,
    );
    assert_eq!(
        json(&menus),
        r#"{"border-width":6}"#,
        "the shipped names.json"
    );
    put(
        &menus_user,
        "names.json",
        r#"{"COM.EXAMPLE.IV": "My Viewer"}"#,
    );
    assert_eq!(
        json(&menus),
        r#"{"border-width":7}"#,
        "the user's names.json first"
    );
}

#[test]
fn the_standard_directories() {
    assert_eq!(SHIPPED_BORDERS_DIR, "/usr/share/escapefromny/borders");
    assert_eq!(SHIPPED_ENV, "SNAKE_SHIPPED_BORDERS_DIR");
    let user = crate::paths::config_borders_dir();
    let default = BorderDirs {
        user: user.clone(),
        shipped: Some(PathBuf::from(SHIPPED_BORDERS_DIR)),
    };
    assert_eq!(BorderDirs::with_shipped_env(None), default);
    assert_eq!(
        BorderDirs::with_shipped_env(Some(OsString::new())),
        default,
        "empty counts as unset"
    );
    assert_eq!(
        BorderDirs::with_shipped_env(Some("/opt/b".into())),
        BorderDirs {
            user,
            shipped: Some(PathBuf::from("/opt/b"))
        }
    );
}
