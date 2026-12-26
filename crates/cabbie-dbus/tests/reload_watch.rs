//! `ConfigWatcher` on real temp trees: changes are picked up, bad ones are
//! notified once and kept out, and `config_error` in `Status()` follows.

mod common;

use std::fs;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use std::sync::Mutex;

use cabbie_dbus::reload::{ConfigWatcher, Reload, Reloader};
use cabbie_dbus::runtime::RuntimeStore;
use cabbie_dbus::status::Dict;
use cabbie_dbus::{BUS_NAME, INTERFACE, OBJECT_PATH, Status};
use common::bus::Bus;
use common::fake::FakeControl;
use common::fixture::Fixture;
use common::notes::Notes;
use common::service::capture;

const DEBOUNCE: Duration = Duration::from_millis(50);
const BOUND: Duration = Duration::from_secs(10);
const BAD: &str = "[[keymap]]\nname = 3\n";

fn keymap(name: &str) -> String {
    format!("[[keymap]]\nname = \"{name}\"\n")
}

/// What a reload produced: the keymap names, or the first error.
#[derive(Debug, PartialEq)]
enum Seen {
    Loaded(Vec<String>),
    Failed(String, bool),
}

fn seen(r: Reload) -> Seen {
    match r {
        Reload::Loaded(c) => Seen::Loaded(c.keymaps().iter().map(|k| k.name().into()).collect()),
        Reload::Failed {
            ref errors,
            notified,
        } => Seen::Failed(errors.first().to_string(), notified),
    }
}

fn watch(reloader: Reloader) -> (ConfigWatcher, Receiver<Seen>) {
    let (tx, rx) = channel();
    let (log, _) = capture();
    let watcher = ConfigWatcher::start(reloader, DEBOUNCE, log, move |r| {
        let _ = tx.send(seen(r));
    })
    .unwrap();
    (watcher, rx)
}

/// Waits for a reload that satisfies `want`, skipping earlier ones (a save
/// may land in more than one burst).
fn until(rx: &Receiver<Seen>, want: impl Fn(&Seen) -> bool) -> Seen {
    loop {
        let s = rx.recv_timeout(BOUND).expect("a reload");
        if want(&s) {
            return s;
        }
    }
}

fn loaded(names: &[&str]) -> impl Fn(&Seen) -> bool {
    let names: Vec<String> = names.iter().map(|&n| n.to_owned()).collect();
    move |s| *s == Seen::Loaded(names.clone())
}

#[test]
fn a_good_change_is_applied() {
    let fx = Fixture::new("good");
    fx.write("keys/keymaps/a.toml", keymap("one"));
    let (_watcher, rx) = watch(Reloader::new(vec![fx.path("keys")], None));
    fx.write("keys/keymaps/a.toml", keymap("two"));
    until(&rx, loaded(&["two"]));
    fx.write("keys/keymaps/b.toml", keymap("three"));
    until(&rx, loaded(&["two", "three"]));
    fs::remove_file(fx.path("keys/keymaps/a.toml")).unwrap();
    until(&rx, loaded(&["three"]));
}

#[test]
fn a_bad_change_is_notified_once_and_recovers() {
    let fx = Fixture::new("bad");
    fx.write("keys/keymaps/a.toml", keymap("good"));
    let (notifier, notes) = Notes::notifier();
    let (_watcher, rx) = watch(Reloader::new(vec![fx.path("keys")], Some(notifier.clone())));
    let bad = fx.write("keys/keymaps/a.toml", BAD);
    let first = until(&rx, |s| matches!(s, Seen::Failed(..)));
    let Seen::Failed(error, true) = first else {
        panic!("the first failure notifies: {first:?}");
    };
    assert!(
        error.starts_with(&format!("{}:2:8:", bad.display())),
        "{error}"
    );
    // Touching the broken file again reloads but does not notify again.
    fx.write("keys/keymaps/a.toml", BAD);
    until(&rx, |s| *s == Seen::Failed(error.clone(), false));
    let shown = notes.after(&notifier);
    assert_eq!(shown.len(), 1, "{shown:?}");
    fx.write("keys/keymaps/a.toml", keymap("fixed"));
    until(&rx, loaded(&["fixed"]));
    assert_eq!(notes.after(&notifier).len(), 1);
}

#[test]
fn a_user_tree_created_later_is_picked_up() {
    let fx = Fixture::new("later");
    fx.write("shipped/keymaps/a.toml", keymap("shipped"));
    let user = fx.path("home/.config/escapefromny/keys");
    let reloader = Reloader::new(vec![fx.path("shipped"), user.clone()], None);
    fs::create_dir_all(fx.path("home")).unwrap();
    let (_watcher, rx) = watch(reloader);
    // Created in one go, the way an installer or `mkdir -p` would.
    fx.write(
        "home/.config/escapefromny/keys/keymaps/b.toml",
        keymap("user"),
    );
    until(&rx, loaded(&["shipped", "user"]));
    // Once it exists it is watched recursively.
    fx.write(
        "home/.config/escapefromny/keys/keymaps/b.toml",
        keymap("user2"),
    );
    until(&rx, loaded(&["shipped", "user2"]));
    // Removing it again falls back to the shipped tree, and it is watched
    // for again.
    fs::remove_dir_all(fx.path("home/.config/escapefromny")).unwrap();
    until(&rx, loaded(&["shipped"]));
    fx.write(
        "home/.config/escapefromny/keys/keymaps/c.toml",
        keymap("again"),
    );
    until(&rx, loaded(&["shipped", "again"]));
}

#[test]
fn a_root_renamed_away_and_replaced_in_one_burst_stays_watched() {
    let fx = Fixture::new("swap");
    fx.write("keys/keymaps/a.toml", keymap("one"));
    fx.write("keys.new/keymaps/a.toml", keymap("two"));
    let (_watcher, rx) = watch(Reloader::new(vec![fx.path("keys")], None));
    // What an editor or a dotfile manager that replaces directories does.
    fs::rename(fx.path("keys"), fx.path("keys.old")).unwrap();
    fs::rename(fx.path("keys.new"), fx.path("keys")).unwrap();
    until(&rx, loaded(&["two"]));
    // The new root is the one watched from now on.
    fx.write("keys/keymaps/a.toml", keymap("three"));
    until(&rx, loaded(&["three"]));
    // And the old one, moved away, is not: the next reload is the edit
    // after it.
    fx.write("keys.old/keymaps/a.toml", keymap("old"));
    fx.write("keys/keymaps/a.toml", keymap("four"));
    assert_eq!(until(&rx, |_| true), Seen::Loaded(vec!["four".into()]));
}

#[test]
fn a_root_removed_and_made_again_in_one_burst_stays_watched() {
    let fx = Fixture::new("remake");
    fx.write("keys/keymaps/a.toml", keymap("one"));
    let (_watcher, rx) = watch(Reloader::new(vec![fx.path("keys")], None));
    fs::remove_dir_all(fx.path("keys")).unwrap();
    fx.write("keys/keymaps/a.toml", keymap("two"));
    until(&rx, loaded(&["two"]));
    fx.write("keys/keymaps/a.toml", keymap("three"));
    until(&rx, loaded(&["three"]));
    // A second time, in case the first only worked by luck of inode reuse.
    fs::remove_dir_all(fx.path("keys")).unwrap();
    fx.write("keys/keymaps/b.toml", keymap("four"));
    until(&rx, loaded(&["four"]));
    fx.write("keys/keymaps/b.toml", keymap("five"));
    until(&rx, loaded(&["five"]));
    // Setting the watches again on each reload does not itself cause one.
    let quiet = rx.recv_timeout(DEBOUNCE * 10);
    assert!(quiet.is_err(), "a reload with no change: {quiet:?}");
}

#[test]
fn changes_outside_the_trees_are_ignored() {
    let fx = Fixture::new("outside");
    fx.write("keys/keymaps/a.toml", keymap("a"));
    let (_watcher, rx) = watch(Reloader::new(vec![fx.path("keys")], None));
    // A sibling of the root shares the parent watch only when the root is
    // missing; here the root exists, so the sibling is not watched at all.
    fx.write("keys-backup/keymaps/a.toml", keymap("nope"));
    // A change inside the root, after it, is the next reload seen.
    fx.write("keys/keymaps/a.toml", keymap("b"));
    assert_eq!(until(&rx, |_| true), Seen::Loaded(vec!["b".into()]));
}

#[test]
fn dropping_the_watcher_stops_its_thread() {
    let fx = Fixture::new("drop");
    fx.write("keys/keymaps/a.toml", keymap("a"));
    let (watcher, rx) = watch(Reloader::new(vec![fx.path("keys")], None));
    drop(watcher);
    // The thread and its callback (holding the sender) are gone.
    assert!(rx.recv_timeout(BOUND).is_err());
}

#[test]
fn status_config_error_follows_reloads() {
    let bus = Bus::start();
    let fx = Fixture::new("status-follows");
    fx.write("keys/keymaps/a.toml", keymap("a"));
    let (store, _) = RuntimeStore::load(fx.path("runtime.toml"));
    let (log, _) = capture();
    let control = FakeControl::default();
    let handle = Arc::new(
        cabbie_dbus::serve(
            bus.builder(),
            control,
            Arc::new(Mutex::new(store)),
            log.clone(),
        )
        .unwrap(),
    );
    let (tx, rx) = channel();
    let service = handle.clone();
    let _watcher = ConfigWatcher::start(
        Reloader::new(vec![fx.path("keys")], None),
        DEBOUNCE,
        log,
        move |r| {
            // What the serve wiring does: a refused change sets the error,
            // a good load clears it.
            service.set_config_error(r.config_error()).unwrap();
            let _ = tx.send(seen(r));
        },
    )
    .unwrap();
    let client = bus.connect();
    let status = || {
        let reply = client
            .call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "Status", &())
            .unwrap();
        Status::from_dict(&reply.body().deserialize::<Dict>().unwrap()).unwrap()
    };
    assert_eq!(status().config_error, None);
    let bad = fx.write("keys/keymaps/a.toml", BAD);
    until(&rx, |s| matches!(s, Seen::Failed(..)));
    let error = status()
        .config_error
        .expect("an error while the last good is kept");
    assert!(
        error.starts_with(&format!("{}:2:8: ", bad.display())),
        "{error}"
    );
    fx.write("keys/keymaps/a.toml", keymap("fixed"));
    until(&rx, loaded(&["fixed"]));
    assert_eq!(status().config_error, None);
}
