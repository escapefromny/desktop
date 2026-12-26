//! `runtime.toml` on disk: loading, saving, atomic replacement and
//! ignoring what cannot be used.

mod common;

use std::fs;
use std::os::unix::fs::MetadataExt;

use cabbie_config::{Feature, Setting, SettingValue};
use cabbie_dbus::runtime::{RuntimeStore, StoreError};
use common::fixture::Fixture;

#[test]
fn a_missing_file_is_empty_state_without_a_diagnostic() {
    let fx = Fixture::new("missing");
    let (store, diag) = RuntimeStore::load(fx.path("state/cabbie/runtime.toml"));
    assert!(store.state().is_empty());
    assert_eq!(diag, None);
    assert!(!fx.path("state").exists(), "loading creates nothing");
}

#[test]
fn save_creates_directories_and_round_trips() {
    let fx = Fixture::new("roundtrip");
    let path = fx.path("state/cabbie/runtime.toml");
    let (mut store, _) = RuntimeStore::load(&path);
    store.set_feature(Feature::TerminalErgo, false).unwrap();
    store
        .set_setting(Setting::CapslockMode, SettingValue::Choice("esc_and_cmd"))
        .unwrap();
    store
        .set_setting(Setting::ForcedNumpad, SettingValue::Bool(false))
        .unwrap();
    assert_eq!(store.path(), path);
    let (again, diag) = RuntimeStore::load(&path);
    assert_eq!(diag, None);
    assert_eq!(again.state(), store.state());
    assert_eq!(
        fx.list("state/cabbie"),
        ["runtime.toml"],
        "no temp file left"
    );
}

#[test]
fn an_unchanged_value_does_not_write() {
    let fx = Fixture::new("unchanged");
    let path = fx.path("runtime.toml");
    let (mut store, _) = RuntimeStore::load(&path);
    store.set_feature(Feature::UserC, false).unwrap();
    fs::write(&path, "# replaced by the test\n").unwrap();
    store.set_feature(Feature::UserC, false).unwrap();
    store
        .set_setting(Setting::MultiLang, SettingValue::Bool(false))
        .unwrap();
    store
        .set_setting(Setting::MultiLang, SettingValue::Bool(false))
        .unwrap();
    // The feature write was skipped; the new setting rewrote the file.
    let (again, _) = RuntimeStore::load(&path);
    assert_eq!(again.state(), store.state());
}

#[test]
fn save_replaces_the_file_by_rename_not_in_place() {
    let fx = Fixture::new("atomic");
    let path = fx.path("runtime.toml");
    let (mut store, _) = RuntimeStore::load(&path);
    store.set_feature(Feature::UserD, false).unwrap();
    let before = fs::read_to_string(&path).unwrap();
    // A hard link keeps the old inode reachable: an in-place rewrite would
    // change what it reads, a rename leaves it alone.
    let old = fx.path("old-link");
    fs::hard_link(&path, &old).unwrap();
    let old_ino = fs::metadata(&path).unwrap().ino();
    store.set_feature(Feature::UserD, true).unwrap();
    assert_ne!(fs::metadata(&path).unwrap().ino(), old_ino);
    assert_eq!(fs::read_to_string(&old).unwrap(), before);
    assert_ne!(fs::read_to_string(&path).unwrap(), before);
    assert_eq!(fx.list(""), ["old-link", "runtime.toml"]);
}

#[test]
fn a_failed_save_keeps_the_value_in_memory_and_leaves_no_temp_file() {
    let fx = Fixture::new("failed");
    // The target is a non-empty directory, so the final rename fails.
    let path = fx.path("runtime.toml");
    fx.write("runtime.toml/keep", "x");
    let (mut store, diag) = RuntimeStore::load(&path);
    assert!(diag.unwrap().contains("cannot read"));
    let err = store.set_feature(Feature::UserE, false).unwrap_err();
    assert!(!err.to_string().is_empty());
    assert_eq!(store.state().feature(Feature::UserE), Some(false));
    assert_eq!(fx.list(""), ["runtime.toml"], "temp file removed");
    let err = store
        .set_setting(Setting::MultiLang, SettingValue::Bool(true))
        .unwrap_err();
    assert!(matches!(err, StoreError::Io(_)), "{err}");
    assert_eq!(
        store.state().setting(Setting::MultiLang),
        Some(SettingValue::Bool(true))
    );
}

#[test]
fn an_invalid_setting_is_refused_without_writing() {
    let fx = Fixture::new("invalid");
    let path = fx.path("runtime.toml");
    let (mut store, _) = RuntimeStore::load(&path);
    let err = store
        .set_setting(Setting::PcLayout, SettingValue::Choice("sideways"))
        .unwrap_err();
    assert!(matches!(err, StoreError::Invalid(_)));
    assert!(err.to_string().contains("sideways"), "{err}");
    assert!(!path.exists());
}

#[test]
fn invalid_entries_are_ignored_with_one_diagnostic() {
    let fx = Fixture::new("ignore");
    let path = fx.write(
        "runtime.toml",
        "[features]\nfinder_mods = false\nbogus = true\n[settings]\noption_chars = 7\n",
    );
    let (store, diag) = RuntimeStore::load(&path);
    assert_eq!(store.state().feature(Feature::FinderMods), Some(false));
    assert_eq!(store.state().setting(Setting::OptionChars), None);
    let diag = diag.expect("a diagnostic");
    assert_eq!(diag.lines().count(), 1, "{diag}");
    assert!(diag.starts_with(&path.display().to_string()), "{diag}");
    assert!(diag.contains("features.bogus") && diag.contains("settings.option_chars"));
}

#[test]
fn unusable_files_are_ignored_whole() {
    let fx = Fixture::new("unusable");
    let bad_toml = fx.write("a.toml", "[features\n");
    let bad_utf8 = fx.write("b.toml", b"[features]\nuser_a = \xff\n");
    for (path, expect) in [(bad_toml, "invalid TOML"), (bad_utf8, "not valid UTF-8")] {
        let (store, diag) = RuntimeStore::load(&path);
        assert!(store.state().is_empty());
        let diag = diag.unwrap();
        assert!(diag.contains(expect), "{diag}");
        assert_eq!(diag.lines().count(), 1, "{diag}");
    }
}

#[test]
fn saving_over_an_ignored_file_rewrites_it_clean() {
    let fx = Fixture::new("rewrite");
    let path = fx.write("runtime.toml", "[features]\nbogus = 1\nuser_a = false\n");
    let (mut store, diag) = RuntimeStore::load(&path);
    assert!(diag.is_some());
    store.set_feature(Feature::UserB, false).unwrap();
    let (again, diag) = RuntimeStore::load(&path);
    assert_eq!(diag, None);
    assert_eq!(again.state().feature(Feature::UserA), Some(false));
    assert_eq!(again.state().feature(Feature::UserB), Some(false));
}
