//! Loading config trees from disk and merging them by filename.

mod fixture;

use std::path::{Path, PathBuf};

use cabbie_config::{Errors, default_roots, load};
use fixture::*;

fn names(roots: &[PathBuf]) -> Vec<String> {
    let cfg = load(roots).unwrap_or_else(|e| panic!("{e}"));
    let mut out: Vec<String> = cfg.modmaps().iter().map(|m| m.name().to_owned()).collect();
    out.extend(cfg.keymaps().iter().map(|k| k.name().to_owned()));
    out
}

fn messages(e: Errors) -> Vec<String> {
    e.iter().map(ToString::to_string).collect()
}

#[test]
fn default_roots_are_shipped_then_user() {
    assert_eq!(
        default_roots(Some(Path::new("/home/me"))),
        [
            PathBuf::from("/usr/share/escapefromny/keys"),
            PathBuf::from("/home/me/.config/escapefromny/keys"),
        ]
    );
    assert_eq!(
        default_roots(None),
        [PathBuf::from("/usr/share/escapefromny/keys")]
    );
}

#[test]
fn missing_roots_are_empty_trees() {
    let f = Fixture::new("missing");
    let cfg = load(&[f.path("nope"), f.path("also/nope")]).unwrap();
    assert!(cfg.keymaps().is_empty());
    assert!(load::<PathBuf>(&[]).unwrap().keymaps().is_empty());
}

#[test]
fn files_merge_by_name_in_filename_order() {
    let f = Fixture::new("merge");
    f.write("shipped/keymaps/10-a.toml", named("shipped a"));
    f.write("shipped/keymaps/30-c.toml", named("shipped c"));
    f.write("shipped/keymaps/9-z.toml", named("shipped 9"));
    f.write(
        "shipped/modmaps/50-m.toml",
        "[[modmap]]\nname = \"shipped m\"\n",
    );
    f.write("user/keymaps/05-mine.toml", named("user 05"));
    f.write(
        "user/keymaps/30-c.toml",
        format!("{}{}", named("user c1"), named("user c2")),
    );
    f.write("user/keymaps/20-b.toml", named("user b"));
    f.write("user/modmaps/50-m.toml", "");
    assert_eq!(
        names(&[f.path("shipped"), f.path("user")]),
        [
            "user 05",
            "shipped a",
            "user b",
            "user c1",
            "user c2",
            "shipped 9"
        ],
        "byte order puts 9-z after 30-c; the user's empty 50-m blanks the shipped one"
    );
    assert_eq!(
        names(&[f.path("user"), f.path("shipped")]),
        [
            "shipped m",
            "user 05",
            "shipped a",
            "user b",
            "shipped c",
            "shipped 9"
        ],
        "later roots win"
    );
}

#[test]
fn only_visible_toml_files_are_read() {
    let f = Fixture::new("visible");
    f.write("t/keymaps/10-a.toml", named("a"));
    f.write("t/keymaps/.hidden.toml", "not toml at all [");
    f.write("t/keymaps/README.md", "not toml at all [");
    f.write("t/keymaps/10-a.toml~", "not toml at all [");
    f.write("t/keymaps/notes.TOML", "not toml at all [");
    f.write("t/other/x.toml", "not toml at all [");
    assert_eq!(names(&[f.path("t")]), ["a"]);
}

#[test]
fn a_user_settings_file_replaces_the_shipped_one_whole() {
    let f = Fixture::new("settings");
    f.write("s/settings.toml", "[state.rename]\ndefault = true\n");
    f.write("s/groups.toml", "[app]\nterms = \"kitty\"\n");
    f.write(
        "s/keymaps/k.toml",
        "[[keymap]]\nname = \"k\"\nwhen = { app = \"@terms\", state = { rename = true } }\n",
    );
    assert!(load(&[f.path("s")]).is_ok());
    f.write("u/settings.toml", "[features]\n");
    f.write("u/groups.toml", "[app]\n");
    let found = messages(load(&[f.path("s"), f.path("u")]).unwrap_err());
    assert_eq!(
        found,
        [
            f.show("{}/s/keymaps/k.toml:3:16: unknown group `@terms`"),
            f.show("{}/s/keymaps/k.toml:3:36: unknown state variable `rename`; declare it in settings.toml as [state.rename]"),
        ]
    );
}

#[test]
fn errors_name_the_file_on_disk() {
    let f = Fixture::new("paths");
    f.write("t/keymaps/a.toml", "[[keymap]]\n");
    f.write("t/modmaps/b.toml", "[[modmap]]\nname = 1\n");
    assert_eq!(
        messages(load(&[f.path("t")]).unwrap_err()),
        [
            f.show("{}/t/modmaps/b.toml:2:8: expected a string, found an integer"),
            f.show("{}/t/keymaps/a.toml:1:1: a keymap needs a `name`"),
        ]
    );
}

#[test]
fn a_root_that_is_not_a_directory() {
    let f = Fixture::new("notdir");
    let root = f.write("file", "");
    assert_eq!(
        messages(load(&[root]).unwrap_err()),
        [f.show("{}/file: a config tree must be a directory")]
    );
}

#[test]
fn non_utf8_is_located_at_the_first_bad_byte() {
    let f = Fixture::new("utf8");
    f.write("t/keymaps/a.toml", b"[[keymap]]\nname = \"caf\xe9\"\n");
    assert_eq!(
        messages(load(&[f.path("t")]).unwrap_err()),
        [f.show("{}/t/keymaps/a.toml:2:12: not valid UTF-8")]
    );
}

#[test]
fn unreadable_files_are_reported_and_the_rest_still_checked() {
    let f = Fixture::new("unreadable");
    f.mkdir("t/keymaps/dir.toml");
    f.write("t/keymaps/z.toml", "[[keymap]]\n");
    let found = messages(load(&[f.path("t")]).unwrap_err());
    assert_eq!(
        found,
        [
            f.show("{}/t/keymaps/dir.toml: is a directory, not a file"),
            f.show("{}/t/keymaps/z.toml:1:1: a keymap needs a `name`"),
        ]
    );
}

#[test]
fn an_unreadable_groups_file_stops_validation() {
    let f = Fixture::new("groupsdir");
    f.mkdir("t/groups.toml");
    f.write(
        "t/keymaps/k.toml",
        "[[keymap]]\nname = \"k\"\nwhen = { app = \"@terms\" }\n",
    );
    assert_eq!(
        messages(load(&[f.path("t")]).unwrap_err()),
        [f.show("{}/t/groups.toml: is a directory, not a file")],
        "no unknown-group error cascades from it"
    );
}

#[test]
fn a_keymaps_entry_that_is_not_a_directory() {
    let f = Fixture::new("kmfile");
    f.write("t/keymaps", "");
    let found = messages(load(&[f.path("t")]).unwrap_err());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with(&f.show("{}/t/keymaps: ")), "{found:?}");
}

#[test]
fn permission_denied_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new("perm");
    let p = f.write("t/keymaps/a.toml", named("a"));
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&p).is_ok() {
        return; // running as root: permissions are not enforced
    }
    assert_eq!(
        messages(load(&[f.path("t")]).unwrap_err()),
        [f.show("{}/t/keymaps/a.toml: permission denied")]
    );
}
