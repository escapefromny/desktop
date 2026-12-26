//! C1: what snake does when cabbie fails or changes. An error, a reply of
//! the wrong length or an older cabbie without DisplayChords gives raw
//! accelerators. StatusChanged clears the chords and raises MenusChanged
//! only when the keymap generation changed (cabbie also sends it on every
//! focus change); a Status without a generation clears them silently. A
//! new owner clears them and raises MenusChanged: when cabbie vanishes
//! the accelerators are raw, when it comes back it is asked again.

mod bus_support;
mod fake_app;
mod fake_cabbie;

use std::time::Duration;

use bus_support::*;
use fake_cabbie::setup::*;
use fake_cabbie::*;

/// The number of DisplayChords calls `cabbie` has had.
fn asked(cabbie: &FakeCabbie) -> usize {
    cabbie.calls().len()
}

/// Opens Tools until it shows `glyphs` for Frob.
fn frob_shows(s: &Setup, glyphs: &str) {
    let items = open_until(s, |i| shown(i, "Frob").1.as_deref() == Some(glyphs));
    assert_eq!(shown(&items, "Frob").0, "<Primary>j");
}

#[test]
fn an_error_reply_is_raw_and_not_asked_again_until_cabbie_changes() {
    let s = setup_with(Bus::new("chords-error"), |a| {
        let c = FakeCabbie::new(a, &TABLE, Some(1));
        c.set(|c| c.reply = Reply::Error);
        Some(c)
    });
    s.focus();
    raw(&s.open_tools());
    raw(&s.open_tools());
    let n = asked(s.cabbie());
    assert!(n >= 1);
    s.open_tools();
    assert_eq!(asked(s.cabbie()), n, "asked again after an error");
    // A new generation asks again.
    s.cabbie().set(|c| {
        c.reply = Reply::Chords;
        c.generation = Some(2);
    });
    s.cabbie().status_changed();
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged on a new generation");
    frob_shows(&s, "⌘J");
}

#[test]
fn a_reply_of_the_wrong_length_is_raw() {
    let s = setup_with(Bus::new("chords-length"), |a| {
        let c = FakeCabbie::new(a, &TABLE, Some(1));
        c.set(|c| c.reply = Reply::WrongLength);
        Some(c)
    });
    s.focus();
    raw(&s.open_tools());
    std::thread::sleep(Duration::from_millis(200));
    raw(&s.open_tools());
}

#[test]
fn empty_chords_are_raw() {
    let s = setup_with(Bus::new("chords-empty"), |a| {
        Some(FakeCabbie::new(a, &[("<Primary>j", "")], Some(1)))
    });
    s.focus();
    raw(&s.open_tools());
    std::thread::sleep(Duration::from_millis(200));
    raw(&s.open_tools());
    assert!(asked(s.cabbie()) >= 1);
}

#[test]
fn an_older_cabbie_is_not_asked_again_until_its_owner_changes() {
    let s = setup_with(Bus::new("chords-old"), |a| {
        Some(FakeCabbie::old(a, Some(1)))
    });
    s.focus();
    raw(&s.open_tools());
    wait_out(&s.bus, "[chords] cabbie has no DisplayChords", 1);
    for _ in 0..3 {
        raw(&s.open_tools());
        s.focus();
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        s.bus
            .snake_out()
            .matches("[chords] cabbie has no DisplayChords")
            .count(),
        1,
        "asked again"
    );
    // A new cabbie, with the method, is asked.
    s.cabbie().vanish();
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged when cabbie vanished");
    let new = FakeCabbie::new(&s.bus.address, &TABLE, Some(1));
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged when cabbie came back");
    frob_shows(&s, "⌘J");
    assert!(asked(&new) >= 1);
}

#[test]
fn status_changed_with_the_same_generation_changes_nothing() {
    let s = with_cabbie("chords-same-gen");
    s.focus();
    frob_shows(&s, "⌘J");
    let n = asked(s.cabbie());
    // cabbie's own focus changes: Status changes, the keymap does not.
    for _ in 0..3 {
        s.cabbie().status_changed();
    }
    assert_eq!(
        count(&s.changed, SETTLE),
        0,
        "MenusChanged without a new generation"
    );
    frob_shows(&s, "⌘J");
    assert_eq!(asked(s.cabbie()), n, "the chords were dropped");
}

#[test]
fn a_new_generation_clears_the_chords_and_raises_menus_changed() {
    let s = with_cabbie("chords-new-gen");
    s.focus();
    frob_shows(&s, "⌘J");
    let n = asked(s.cabbie());
    s.cabbie().set(|c| {
        c.table.insert("<Primary>j".into(), "Ctrl-J".into());
        c.generation = Some(2);
    });
    s.cabbie().status_changed();
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged on a new generation");
    assert_eq!(count(&s.changed, SETTLE), 0, "more than one MenusChanged");
    s.focus();
    frob_shows(&s, "⌃J");
    assert!(asked(s.cabbie()) > n, "not asked again");
}

#[test]
fn a_status_without_a_generation_clears_the_chords_silently() {
    let s = with_cabbie("chords-no-gen");
    s.focus();
    frob_shows(&s, "⌘J");
    let n = asked(s.cabbie());
    s.cabbie().set(|c| {
        c.table.insert("<Primary>j".into(), "Option-J".into());
        c.generation = None;
    });
    s.cabbie().status_changed();
    assert_eq!(
        count(&s.changed, SETTLE),
        0,
        "MenusChanged without a generation"
    );
    frob_shows(&s, "⌥J");
    assert!(asked(s.cabbie()) > n, "not asked again");
}

#[test]
fn a_status_changed_from_another_connection_is_ignored() {
    let s = with_cabbie("chords-spoof");
    s.focus();
    frob_shows(&s, "⌘J");
    s.cabbie().set(|c| c.generation = Some(5));
    // Not cabbie's owner: snake does not even read Status.
    s.c.conn
        .emit_signal(
            None::<&str>,
            CABBIE_PATH,
            CABBIE_IFACE,
            "StatusChanged",
            &(),
        )
        .unwrap();
    assert_eq!(
        count(&s.changed, SETTLE),
        0,
        "MenusChanged for a signal not from cabbie"
    );
}

#[test]
fn when_cabbie_vanishes_the_accelerators_are_raw_and_it_is_asked_again_when_back() {
    let s = with_cabbie("chords-owner");
    s.focus();
    frob_shows(&s, "⌘J");
    s.cabbie().vanish();
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged when cabbie vanished");
    s.focus();
    raw(&s.open_tools());
    let back = FakeCabbie::new(&s.bus.address, &[("<Primary>j", "Ctrl-Option-J")], Some(1));
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged when cabbie came back");
    s.focus();
    frob_shows(&s, "⌃⌥J");
    assert!(asked(&back) >= 1, "the new cabbie was not asked");
    assert_eq!(
        count(&s.changed, SETTLE),
        0,
        "more MenusChanged than owner changes"
    );
}

#[test]
fn a_lookup_that_lands_after_cabbie_changed_is_dropped() {
    let s = with_cabbie("chords-stale");
    s.cabbie().set(|c| c.delay_ms = 800);
    s.focus();
    raw(&s.open_tools());
    // While the lookup runs, cabbie is replaced. The old one's answer
    // (⌘J, after the change) must not be kept.
    s.cabbie().vanish();
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged when cabbie vanished");
    let cabbie2 = FakeCabbie::new(&s.bus.address, &[], Some(1));
    s.changed
        .recv_timeout(SETTLE)
        .expect("no MenusChanged when cabbie came back");
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(asked(s.cabbie()), 1, "the old cabbie was not asked once");
    // The old cabbie answered ⌘J after the change: dropped, so the new
    // owner (which maps nothing) is asked and the accelerator is raw.
    raw(&s.open_tools());
    std::thread::sleep(Duration::from_millis(200));
    raw(&s.open_tools());
    assert!(asked(&cabbie2) >= 1, "the new owner was not asked");
}
