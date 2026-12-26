//! IBus is not running (keys.md, Errors and edge cases): `unicode` actions
//! are skipped, with one log line and one notification per session, and
//! Option falls through to Alt plus the key. The warning comes with the
//! first action actually skipped, not when IBus is first seen absent, so
//! cabbie starting before ibus-daemon is no false alarm (R-R2-C-4). IBus
//! is a fake owning `org.freedesktop.IBus` on the private bus.

use std::sync::mpsc;

use super::support::signals::TIMEOUT;
use super::*;

const SUMMARY: &str = "cabbie: IBus is not running";
const LOGGED: &str = crate::session::effects::IBUS_MISSING;

/// A rig whose Option-E types é through IBus when `when` holds.
fn rig_when(settings: &str, when: &str, no_ibus: bool) -> Rig {
    Rig::start(Options {
        settings: Some(format!("{SETTINGS}{settings}")),
        files: vec![keymap("oc", when, "\"Option-E\" = { unicode = \"é\" }")],
        devices: kbd(),
        no_ibus,
        ..Options::default()
    })
}

fn rig_with(settings: &str, no_ibus: bool) -> Rig {
    rig_when(settings, "{}", no_ibus)
}

/// As the shipped option characters are: only under `option_chars`.
fn rig_option_chars(settings: &str) -> Rig {
    rig_when(settings, "{ setting = { option_chars = \"us\" } }", true)
}

fn rig(no_ibus: bool) -> Rig {
    rig_with("", no_ibus)
}

/// Option-E, tapped, and the keys that went out.
fn option_e(rig: &mut Rig) -> Vec<(u16, i32)> {
    let dev = rig.id("event4");
    for (k, v) in [("LEFTALT", 1), ("E", 1), ("E", 0), ("LEFTALT", 0)] {
        rig.key(dev, code(k), v);
    }
    rig.settle();
    rig.seen.take_keys()
}

/// Ctrl-Shift-U, E, 9, Space went out: é through IBus Unicode entry.
fn typed_unicode(keys: &[(u16, i32)]) -> bool {
    ["U", "E", "9", "SPACE"].iter().all(|k| presses(keys, k))
}

/// Alt plus E, through the role defaults.
fn alt_e() -> Vec<(u16, i32)> {
    vec![
        (code("LEFTALT"), 1),
        (code("E"), 1),
        (code("E"), 0),
        (code("LEFTALT"), 0),
    ]
}

fn warnings(rig: &mut Rig) -> (usize, usize) {
    rig.settle();
    let shown = rig.notes.summaries();
    let notified = shown.iter().filter(|s| *s == SUMMARY).count();
    let logged = rig.logged().iter().filter(|l| *l == LOGGED).count();
    (notified, logged)
}

#[test]
fn with_ibus_running_unicode_types_and_nothing_warns() {
    let mut rig = rig(false);
    assert!(rig.engine_ibus());
    let keys = option_e(&mut rig);
    assert!(typed_unicode(&keys), "{keys:?}");
    assert_eq!(warnings(&mut rig), (0, 0));
    assert!(rig.notes.summaries().is_empty());
}

#[test]
fn without_ibus_at_start_option_is_alt_with_one_warning() {
    let mut rig = rig(true);
    assert!(!rig.engine_ibus());
    assert_eq!(warnings(&mut rig), (0, 0), "nothing skipped yet");
    for _ in 0..3 {
        assert_eq!(option_e(&mut rig), alt_e());
    }
    assert_eq!(warnings(&mut rig), (1, 1));
    assert_eq!(rig.notes.summaries(), [SUMMARY]);
}

#[test]
fn ibus_appearing_brings_unicode_back() {
    let mut rig = rig(true);
    rig.start_ibus();
    rig.await_ibus(true);
    let keys = option_e(&mut rig);
    assert!(typed_unicode(&keys), "{keys:?}");
    assert_eq!(
        warnings(&mut rig),
        (0, 0),
        "back before anything was skipped: no false alarm"
    );
}

#[test]
fn ibus_disappearing_warns_once_however_often_it_goes() {
    let mut rig = rig(false);
    rig.stop_ibus();
    rig.await_ibus(false);
    assert_eq!(warnings(&mut rig), (0, 0), "gone, but nothing skipped yet");
    assert_eq!(option_e(&mut rig), alt_e());
    assert_eq!(warnings(&mut rig), (1, 1));
    assert_eq!(option_e(&mut rig), alt_e());
    assert_eq!(warnings(&mut rig), (1, 1));
    rig.start_ibus();
    rig.await_ibus(true);
    assert!(typed_unicode(&option_e(&mut rig)));
    rig.stop_ibus();
    rig.await_ibus(false);
    assert_eq!(option_e(&mut rig), alt_e());
    assert_eq!(warnings(&mut rig), (1, 1), "once per session");
}

#[test]
fn with_option_chars_off_nothing_is_skipped_and_nothing_warns() {
    let mut rig = rig_option_chars("[settings]\noption_chars = \"off\"\n");
    assert_eq!(option_e(&mut rig), alt_e(), "plain Option-E: Alt-E");
    assert_eq!(warnings(&mut rig), (0, 0));
}

#[test]
fn option_chars_turned_on_later_warns_at_the_first_skip() {
    let mut rig = rig_option_chars("[settings]\noption_chars = \"off\"\n");
    let value = zbus::zvariant::Value::from("us");
    rig.call("SetSetting", &("option_chars", value)).unwrap();
    assert_eq!(warnings(&mut rig), (0, 0), "nothing skipped yet");
    assert_eq!(option_e(&mut rig), alt_e());
    assert_eq!(warnings(&mut rig), (1, 1));
}

#[test]
fn a_unicode_row_outside_option_chars_warns_when_it_is_skipped() {
    // Whatever the source of the action, a skip is what needs telling.
    let mut rig = rig_with("[settings]\noption_chars = \"off\"\n", true);
    assert_eq!(option_e(&mut rig), alt_e());
    assert_eq!(warnings(&mut rig), (1, 1));
}

#[test]
fn another_name_changing_owner_is_not_ibus() {
    let mut rig = rig(false);
    let other = rig
        .bus
        .bus()
        .builder()
        .unwrap()
        .name("org.freedesktop.IBus.Panel")
        .unwrap()
        .build()
        .unwrap();
    drop(other);
    rig.settle();
    assert!(rig.engine_ibus());
    assert!(typed_unicode(&option_e(&mut rig)));
}

#[test]
fn stopping_the_session_ends_the_ibus_watcher() {
    let rig = rig(false);
    let (done, stopped) = mpsc::channel();
    std::thread::spawn(move || {
        rig.stop();
        let _ = done.send(());
    });
    stopped
        .recv_timeout(TIMEOUT)
        .expect("the session stops, IBus watcher included");
}
