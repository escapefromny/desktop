//! `Reloader`: loading temp trees, keeping the last good config's place,
//! and notifying about each refused change once.

mod common;

use cabbie_dbus::notifications::Kind;
use cabbie_dbus::reload::{Reload, Reloader, error_summary};
use common::fixture::Fixture;
use common::notes::Notes;

fn keymap(name: &str) -> String {
    format!("[[keymap]]\nname = \"{name}\"\n")
}

const BAD: &str = "[[keymap]]\nname = 3\n";

fn loaded(r: Reload) -> Vec<String> {
    match r {
        Reload::Loaded(c) => c.keymaps().iter().map(|k| k.name().to_owned()).collect(),
        Reload::Failed { errors, .. } => panic!("expected a load, got:\n{errors}"),
    }
}

fn failed(r: Reload) -> (String, bool) {
    match r {
        Reload::Failed { errors, notified } => (error_summary(&errors), notified),
        Reload::Loaded(_) => panic!("expected a failure"),
    }
}

#[test]
fn loads_the_merged_trees() {
    let fx = Fixture::new("merge");
    fx.write("shipped/keymaps/10-a.toml", keymap("shipped-a"));
    fx.write("shipped/keymaps/20-b.toml", keymap("shipped-b"));
    fx.write("user/keymaps/20-b.toml", keymap("user-b"));
    let mut r = Reloader::new(vec![fx.path("shipped"), fx.path("user")], None);
    assert_eq!(r.roots(), [fx.path("shipped"), fx.path("user")]);
    let reload = r.reload();
    assert_eq!(reload.config_error(), None);
    assert_eq!(loaded(reload), ["shipped-a", "user-b"]);
}

#[test]
fn a_refused_change_is_notified_once_until_the_errors_change() {
    let fx = Fixture::new("once");
    let (notifier, notes) = Notes::notifier();
    let mut r = Reloader::new(vec![fx.path("keys")], Some(notifier.clone()));
    fx.write("keys/keymaps/a.toml", keymap("a"));
    assert_eq!(loaded(r.reload()), ["a"]);

    let bad = fx.write("keys/keymaps/a.toml", BAD);
    let (summary, notified) = failed(r.reload());
    assert!(notified);
    assert!(
        summary.starts_with(&format!("{}:2:8: ", bad.display())),
        "file, line and column: {summary}"
    );
    let shown = notes.after(&notifier);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, Kind::ConfigError);
    assert!(shown[0].body.starts_with(&summary), "{}", shown[0].body);

    // Saving the same broken file again is not a new error.
    fx.write("keys/keymaps/a.toml", BAD);
    assert_eq!(failed(r.reload()), (summary.clone(), false));
    assert_eq!(notes.after(&notifier).len(), 1);

    // A different error is.
    fx.write("keys/keymaps/a.toml", "[[keymap]\n");
    let (other, notified) = failed(r.reload());
    assert!(notified && other != summary);
    assert_eq!(notes.after(&notifier).len(), 2);

    // Recovery clears the memory: the first error is new again afterwards.
    fx.write("keys/keymaps/a.toml", keymap("fixed"));
    let reload = r.reload();
    assert_eq!(reload.config_error(), None);
    assert_eq!(loaded(reload), ["fixed"]);
    fx.write("keys/keymaps/a.toml", BAD);
    assert!(failed(r.reload()).1);
    assert_eq!(notes.after(&notifier).len(), 3);
}

#[test]
fn every_error_is_counted_but_the_first_is_named() {
    let fx = Fixture::new("count");
    let (notifier, notes) = Notes::notifier();
    fx.write("keys/keymaps/a.toml", BAD);
    fx.write("keys/keymaps/b.toml", BAD);
    fx.write("keys/keymaps/c.toml", BAD);
    let mut r = Reloader::new(vec![fx.path("keys")], Some(notifier.clone()));
    let reload = r.reload();
    let error = reload.config_error().unwrap();
    assert!(error.contains("a.toml:2:8:"), "{error}");
    let shown = notes.after(&notifier);
    assert!(
        shown[0].body.contains("(and 2 more errors)"),
        "{}",
        shown[0].body
    );
}

#[test]
fn a_startup_failure_is_notified_and_not_repeated() {
    let fx = Fixture::new("startup");
    let (notifier, notes) = Notes::notifier();
    fx.write("keys/settings.toml", "[bogus]\n");
    let mut r = Reloader::new(vec![fx.path("keys")], Some(notifier.clone()));
    assert!(failed(r.reload()).1, "no good config yet: still notified");
    assert!(!failed(r.reload()).1);
    assert_eq!(notes.after(&notifier).len(), 1);
}

#[test]
fn the_last_good_config_can_turn_error_notifications_off() {
    let fx = Fixture::new("quiet");
    let (notifier, notes) = Notes::notifier();
    fx.write(
        "keys/settings.toml",
        "[notifications]\nconfig_errors = false\n",
    );
    let mut r = Reloader::new(vec![fx.path("keys")], Some(notifier.clone()));
    loaded(r.reload());
    fx.write("keys/keymaps/a.toml", BAD);
    let reload = r.reload();
    assert!(reload.config_error().is_some(), "still reported in Status");
    assert!(!failed(reload).1);
    // Turning them back on takes a good load that says so.
    fx.write("keys/settings.toml", "");
    fx.write("keys/keymaps/a.toml", keymap("a"));
    loaded(r.reload());
    fx.write("keys/keymaps/a.toml", BAD);
    assert!(failed(r.reload()).1);
    let shown = notes.after(&notifier);
    assert_eq!(shown.len(), 1);
}

#[test]
fn without_a_notifier_failures_are_only_reported() {
    let fx = Fixture::new("no-notifier");
    fx.write("keys/keymaps/a.toml", BAD);
    let mut r = Reloader::new(vec![fx.path("keys")], None);
    let (summary, notified) = failed(r.reload());
    assert!(!notified);
    assert!(summary.contains("a.toml"));
}

#[test]
fn unreadable_files_name_the_file() {
    let fx = Fixture::new("unreadable");
    fx.write("keys/keymaps/a.toml", b"[[keymap]]\nname = \"\xff\"\n");
    let mut r = Reloader::new(vec![fx.path("keys")], None);
    let error = r.reload().config_error().unwrap();
    assert!(
        error.contains("a.toml") && error.contains("UTF-8"),
        "{error}"
    );
}
