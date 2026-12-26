//! `a:` items with a real snake and a fake AT-SPI app on private buses
//! (`a11y_fake`): an action runs in the focused window's frame; the A1-11
//! keystroke fallback is answered only while the focus it was offered for
//! is current (M1b-1), even while the next focus is still being built
//! (M1b-9), and a refresh of the same window keeps it (FX-4); nothing runs in the window left while the FocusChanged for
//! another window is in flight (M1b-7); and an `a:` id still offered after
//! the accessibility bus stopped runs nothing (review M1b-5, m1).

mod a11y_fake;
mod bus_support;

use std::time::Duration;

use a11y_fake::slow_harvest::{focus_in_background, SlowHarvest};
use a11y_fake::*;

const APP: &str = "org.example.A11yFake";

/// An app with no curated or exported menu whose harvest runs until the
/// test ends it: its FocusChanged takes `FOCUS_WAIT` (500 ms) or more.
const SLOW_APP: &str = "org.example.A11ySlowHarvest";

/// File: Save runs `doc.save`; Edit: Paste runs the widget action
/// `clipboard.paste`, then its keystroke.
const CURATED: &str = r#"{"format": 2, "menus": [
    {"role": "file", "label": "File", "items": [
        {"label": "Save", "accel": "<Primary>s", "sources": [{"action": "doc.save"}]}]},
    {"role": "edit", "label": "Edit", "items": [
        {"label": "Paste", "accel": "<Primary>v", "sources": [{"action": "clipboard.paste"}]}]}
]}"#;

fn world(tag: &str, titles: &[&str]) -> World {
    let w = World::start(tag, titles, &[(APP, CURATED)]);
    for f in &w.frames {
        f.list(&["window.close", "doc.save", "clipboard.paste"]);
    }
    w
}

/// Focuses `window_id` and opens Edit: Paste is offered as `a:`.
fn offer_paste(w: &World, window_id: u32) {
    w.frame(window_id).set_active(true);
    w.focus(APP, window_id);
    let edit = w.open("k:edit");
    assert_eq!(entry(&edit, "Paste")["id"], "a:clipboard.paste", "{edit:?}\n{}", w.log());
}

/// ActivateItem for Paste on a thread, while `meanwhile` runs; its reply.
fn paste_while(w: &World, meanwhile: impl FnOnce()) -> String {
    let c = w.client.clone();
    let paste = std::thread::spawn(move || call(&c, "ActivateItem", &("a:clipboard.paste", "clipboard.paste")));
    std::thread::sleep(Duration::from_millis(150));
    meanwhile();
    paste.join().unwrap()
}

#[test]
fn the_keystroke_fallback_needs_the_focus_it_was_offered_for() {
    let w = world("m1b1", &["One", "Two"]);
    // A1-11 end to end: the window does not get the keyboard back in
    // time, so the widget action is not sent and its keystroke is.
    offer_paste(&w, 1);
    w.frame(1).set_active(false);
    assert_eq!(paste_while(&w, || {}), "<Primary>v", "{}", w.log());
    assert!(w.frame(1).done().is_empty());

    // M1b-1: focus moves to another window during the activation (A1
    // waits up to 500 ms for the keyboard): no keystroke, which would
    // reach that other window.
    offer_paste(&w, 1);
    w.frame(1).set_active(false);
    let reply = paste_while(&w, || {
        w.focus(APP, 2);
    });
    assert_eq!(reply, "", "{}", w.log());
    assert!(w.log().contains("focus changed during the activation"), "{}", w.log());
    assert!(w.frame(1).done().is_empty() && w.frame(2).done().is_empty());

    // With the window active, the action itself runs, and no keystroke.
    offer_paste(&w, 1);
    assert_eq!(w.activate("a:clipboard.paste", "clipboard.paste"), "");
    assert_eq!(w.frame(1).done(), ["clipboard.paste"]);
}

#[test]
fn no_keystroke_while_the_next_focus_is_still_being_built() {
    // M1b-9 (b): A1 gives up (NotOnFocus, after 500 ms) while the
    // FocusChanged for window 2 still waits for its app's harvest. That
    // focus is not installed yet, so the offered set is still window 1's;
    // only the focus sequence shows that focus has moved.
    let w = world("m1b9", &["One", "Two"]);
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    offer_paste(&w, 1);
    w.frame(1).set_active(false);
    let c = w.client.clone();
    let paste = std::thread::spawn(move || call(&c, "ActivateItem", &("a:clipboard.paste", "clipboard.paste")));
    std::thread::sleep(Duration::from_millis(250));
    let focus = focus_in_background(&w, SLOW_APP, 2);
    let reply = paste.join().unwrap();
    let in_flight = !focus.is_finished();
    slow.release();
    focus.join().unwrap();
    assert!(in_flight, "window 2's focus ended before A1 gave up\n{}", w.log());
    assert_eq!(reply, "", "{}", w.log());
    assert!(w.log().contains("focus changed during the activation"), "{}", w.log());
    assert!(w.frame(1).done().is_empty() && w.frame(2).done().is_empty());
}

#[test]
fn a_refresh_of_the_same_window_keeps_the_keystroke_fallback() {
    // FX-4: while A1 waits for the keyboard, a FocusChanged for the same
    // window (S1-15's refresh, or the extension's retry) is no focus
    // change: the keystroke is still answered, in flight or installed.
    let w = world("fx4", &["One", "Two"]);
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);

    // Installed before A1 gives up: the refresh is in the lineage.
    offer_paste(&w, 1);
    w.frame(1).set_active(false);
    assert_eq!(paste_while(&w, || { w.focus(APP, 1); }), "<Primary>v", "{}", w.log());

    // Still in flight when A1 gives up (its harvest is held).
    offer_paste(&w, 1);
    w.frame(1).set_active(false);
    let mut focus = None;
    let reply = paste_while(&w, || focus = Some(focus_in_background(&w, SLOW_APP, 1)));
    let focus = focus.unwrap();
    let in_flight = !focus.is_finished();
    slow.release();
    focus.join().unwrap();
    assert!(in_flight, "the refresh ended before A1 gave up\n{}", w.log());
    assert_eq!(reply, "<Primary>v", "{}", w.log());
    assert!(!w.log().contains("focus changed during the activation"), "{}", w.log());

    // Away to window 2 and back: the latest FocusChanged is window 1's
    // again, but window 2's focus was installed in between, so the focus
    // the item was offered for is gone: no keystroke.
    offer_paste(&w, 1);
    w.frame(1).set_active(false);
    let reply = paste_while(&w, || {
        w.focus(APP, 2);
        w.focus(APP, 1);
    });
    assert_eq!(reply, "", "{}", w.log());
    assert!(w.log().contains("focus changed during the activation"), "{}", w.log());
    assert!(w.frame(1).done().is_empty() && w.frame(2).done().is_empty(), "{}", w.log());
}

#[test]
fn nothing_runs_in_the_window_left_while_the_next_focus_is_in_flight() {
    // M1b-7: window 2 takes the focus; until its FocusChanged installs,
    // window 1's context and offered ids are current, and the bar the
    // click comes from is still window 1's. Its `a:doc.save` (as
    // `a:win.close` would) must not run in window 1.
    let w = world("m1b7", &["One", "Two"]);
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    w.focus(APP, 1);
    assert_eq!(entry(&w.open("k:file"), "Save")["id"], "a:doc.save");
    let focus = focus_in_background(&w, SLOW_APP, 2);
    std::thread::sleep(Duration::from_millis(150));
    let reply = w.activate("a:doc.save", "doc.save");
    let in_flight = !focus.is_finished();
    slow.release();
    focus.join().unwrap();
    assert!(in_flight, "window 2's focus ended before the click\n{}", w.log());
    assert_eq!(reply, "");
    assert!(w.log().contains(r#"refused "a:doc.save": a focus change to window 2 is in flight"#), "{}", w.log());
    assert!(w.frame(1).done().is_empty() && w.frame(2).done().is_empty(), "{}", w.log());
    // Back on window 1, once installed, its items run again.
    w.focus(APP, 1);
    assert_eq!(entry(&w.open("k:file"), "Save")["id"], "a:doc.save");
    assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    assert_eq!(w.frame(1).done(), ["doc.save"]);
}

#[test]
fn a_focus_of_the_same_window_in_flight_holds_no_click_back() {
    // The guard compares windows only: a FocusChanged for the window the
    // bar shows (a retry, or S1-15's refresh) leaves its items running. A
    // slow app on the same window id stands in for a slow refresh.
    let w = world("m1b7s", &["One"]);
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    w.focus(APP, 1);
    assert_eq!(entry(&w.open("k:file"), "Save")["id"], "a:doc.save");
    let focus = focus_in_background(&w, SLOW_APP, 1);
    std::thread::sleep(Duration::from_millis(150));
    let reply = w.activate("a:doc.save", "doc.save");
    let in_flight = !focus.is_finished();
    slow.release();
    focus.join().unwrap();
    assert!(in_flight, "the focus ended before the click\n{}", w.log());
    assert_eq!(reply, "");
    assert_eq!(w.frame(1).done(), ["doc.save"], "{}", w.log());
    assert!(!w.log().contains("is in flight"), "{}", w.log());
}

#[test]
fn each_window_of_an_app_runs_its_own_actions() {
    // M1b-2: two windows of one app; each focus maps its own frame.
    let w = world("m1b2", &["One", "Two"]);
    for window_id in [1, 2, 1] {
        w.focus(APP, window_id);
        let file = w.open("k:file");
        assert_eq!(entry(&file, "Save")["id"], "a:doc.save");
        assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    }
    assert_eq!(w.frame(1).done(), ["doc.save", "doc.save"]);
    assert_eq!(w.frame(2).done(), ["doc.save"]);
}

#[test]
fn an_atspi_item_offered_before_the_bus_stopped_runs_nothing() {
    // Review M1b-5, m1: S1-15 keeps what was offered across a refresh of
    // the same window, and a refresh after the accessibility bus stopped
    // does not use AT-SPI: an a: id offered before must not run.
    let mut w = world("m1", &["One"]);
    w.focus(APP, 1);
    assert_eq!(entry(&w.open("k:file"), "Save")["id"], "a:doc.save");
    assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    assert_eq!(w.frame(1).done(), ["doc.save"]);
    w.a11y_off();
    w.focus(APP, 1);
    assert!(w.log().contains("AT-SPI not used"), "{}", w.log());
    assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(w.frame(1).done(), ["doc.save"], "an a: item ran without AT-SPI");
    // Shown now by its keystroke.
    let save = entry(&w.open("k:file"), "Save").clone();
    assert_eq!((save["id"].as_str(), save["accel"].as_str()), (Some(""), Some("<Primary>s")), "{save:?}");
}
