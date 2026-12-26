//! AT-SPI reads with a real snake and a fake AT-SPI app on private buses
//! (`a11y_fake`): a curated menu's AT-SPI sources are read again when a
//! menu opens (review M1b-5, m8); FocusChanged never waits for a
//! focus-time read (R4-1, B1-12; before, m11: 250 ms at most); and the
//! read, when it lands with a result that changes the frame, raises
//! MenusChanged once, while the same focus is current, and the refetch
//! gets that frame from it without reading again (M1b-3, R4-1).

mod a11y_fake;
mod bus_support;

use std::time::{Duration, Instant};

use a11y_fake::*;

const CURATED_APP: &str = "org.example.A11yCurated";
const CURATED: &str = r#"{"format": 2, "menus": [
    {"role": "file", "label": "File", "items": [
        {"label": "Save", "accel": "<Primary>s", "sources": [{"action": "doc.save"}]}]}
]}"#;

/// Apps with no curated menu, no exported menu and no harvest: steps 3 to
/// 5, decided by what AT-SPI lists.
const SLOW_APP: &str = "org.example.A11ySlow";
const OTHER_APP: &str = "org.example.A11yOther";

/// An action the layout table places (Edit: Find…): listed, it makes the
/// window a step-4 one.
const FIND: &str = "page.begin-search";

/// A1's `focus_in` waits up to 1 s for an inactive window to become
/// active; the late result comes after that.
const LATE: Duration = Duration::from_millis(2500);
/// A read of an active window lands within this.
const SOON: Duration = Duration::from_millis(1000);
/// FocusChanged for an app with nothing to wait for, read or not.
const FAST: Duration = Duration::from_millis(200);

fn find_offered(w: &World) -> bool {
    ids(&w.open("k:edit")).contains(&format!("a:{FIND}"))
}

#[test]
fn a_curated_atspi_item_is_read_again_when_its_menu_opens() {
    let w = World::start("m8", &["One"], &[(CURATED_APP, CURATED)]);
    w.frame(1).list(&["window.close"]);
    w.focus(CURATED_APP, 1);
    // Known (curated) and absent: disabled (L1-4), no keystroke.
    let save = entry(&w.open("k:file"), "Save").clone();
    assert_eq!((save["id"].as_str(), save["enabled"].as_bool()), (Some("a:doc.save"), Some(false)), "{save:?}");
    // The app enables it: the next open sees it, with no new focus.
    w.frame(1).list(&["window.close", "doc.save"]);
    let save = entry(&w.open("k:file"), "Save").clone();
    assert_eq!((save["id"].as_str(), save["enabled"].as_bool()), (Some("a:doc.save"), Some(true)), "{save:?}");
    // Run by its action, it shows the curated menu's own accelerator (X1).
    assert_eq!(save["accel"], "<Primary>s");
    assert_eq!(w.activate("a:doc.save", "doc.save"), "");
    assert_eq!(w.frame(1).done(), ["doc.save"]);
}

#[test]
fn a_focus_read_is_never_waited_for() {
    let w = World::start("m11", &["Doc"], &[(CURATED_APP, CURATED)]);
    let changed = w.menus_changed();
    w.frame(1).list(&[FIND]);
    // A1 waits up to 1 s for the window to become active: the read takes
    // that long. FocusChanged does not, for steps 3 to 5 or a curated menu.
    w.frame(1).set_active(false);
    for app in [SLOW_APP, CURATED_APP] {
        let started = Instant::now();
        w.focus(app, 1);
        let took = started.elapsed();
        assert!(took < FAST, "{app}: FocusChanged took {took:?}\n{}", w.log());
    }
    assert!(!w.log().contains("no answer within"), "{}", w.log());
    // Without the read: step 5.
    w.focus(SLOW_APP, 1);
    assert!(!find_offered(&w), "step 4 without the read");
    assert!(count(&changed, LATE) <= 1, "{}", w.log());
}

#[test]
fn the_frame_comes_first_and_a_read_that_changes_it_follows_once() {
    let w = World::start("b112", &["Doc"], &[]);
    let changed = w.menus_changed();
    w.frame(1).list(&[FIND]);
    let (first, refetch) = w.focus_and_refetch(&changed, SLOW_APP, 1, SOON);
    // The first frame is the one that needs no AT-SPI answer: step 5,
    // keystroke convention unknown.
    assert!(w.log().contains("keystroke convention: Unknown"), "{}", w.log());
    assert!(w.log().contains("the AT-SPI reads change the frame (step harvest): emitting MenusChanged"), "{}", w.log());
    // The bar's labels are the same; the step is not (L1: Find is placed).
    assert_eq!(first, refetch);
    // The refetch is served from the reads: no second walk, no update loop.
    assert!(w.log().contains("the refetch snake asked for: using the focus's AT-SPI reads"), "{}", w.log());
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
    assert!(find_offered(&w), "{}", w.log());
    assert_eq!(count(&changed, SOON), 0, "{}", w.log());
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
    // Its items run.
    assert_eq!(w.activate(&format!("a:{FIND}"), FIND), "");
    assert_eq!(w.frame(1).done(), [FIND]);
}

#[test]
fn a_late_focus_read_that_changes_the_step_refreshes_the_bar_once() {
    let w = World::start("m1b3", &["Doc"], &[]);
    let changed = w.menus_changed();
    w.frame(1).list(&[FIND]);
    w.frame(1).set_active(false);
    w.focus(SLOW_APP, 1);
    assert!(!find_offered(&w), "{}", w.log());
    assert_eq!(count(&changed, LATE), 1, "{}", w.log());
    assert!(w.log().contains("the AT-SPI reads change the frame (step harvest)"), "{}", w.log());
    // The extension's refetch: the late result, at once, without a second
    // read of the window (which is still slow).
    let started = Instant::now();
    w.focus(SLOW_APP, 1);
    assert!(started.elapsed() < FAST);
    assert!(find_offered(&w), "{}", w.log());
    // One per focus: the refetch waits for nothing more.
    assert_eq!(count(&changed, LATE), 0, "{}", w.log());
    // A later focus of the window reads it again (still slow: step 5, and
    // one more MenusChanged for that focus).
    w.focus(SLOW_APP, 1);
    assert!(!find_offered(&w));
    assert_eq!(count(&changed, LATE), 1, "{}", w.log());
}

#[test]
fn a_late_focus_read_raises_nothing_after_focus_moved_on() {
    let w = World::start("m1b3m", &["Doc", "Other"], &[(CURATED_APP, CURATED)]);
    let changed = w.menus_changed();
    w.frame(1).list(&[FIND]);
    w.frame(1).set_active(false);
    w.frame(2).list(&["doc.save"]);
    w.focus(SLOW_APP, 1);
    // A curated menu, whose reads never change the bar.
    w.focus(CURATED_APP, 2);
    assert_eq!(count(&changed, LATE), 0, "{}", w.log());
    assert!(w.log().contains("the AT-SPI reads came after focus moved on"), "{}", w.log());
    // The late result is not used by the next focus of the window either.
    w.frame(1).set_active(true);
    w.frame(1).list(&["foo.bar"]);
    w.focus(SLOW_APP, 1);
    assert!(!find_offered(&w), "{}", w.log());
}

#[test]
fn a_read_that_changes_nothing_raises_nothing() {
    let w = World::start("m1b3k", &["Doc"], &[(CURATED_APP, CURATED)]);
    let changed = w.menus_changed();
    w.frame(1).list(&["doc.save"]);
    // A curated menu: the actions read change no label of the bar.
    w.frame(1).set_active(false);
    w.focus(CURATED_APP, 1);
    assert_eq!(count(&changed, LATE), 0, "{}", w.log());
    assert!(w.log().contains("the AT-SPI reads keep the frame (step curated)"), "{}", w.log());
    // A window AT-SPI cannot map (no app has its pid): both reads fail,
    // step 5 as sent.
    w.frame(1).set_active(true);
    w.focus_pid(SLOW_APP, 1, 1);
    assert_eq!(count(&changed, SOON), 0, "{}", w.log());
    assert!(w.log().contains("the AT-SPI reads keep the frame (step standard)"), "{}", w.log());
}

/// A1-10 holds for the read that answers the focus: the window becomes
/// active only after the focus, and the update waits for that (up to 1 s)
/// and has the focus captured then.
#[test]
fn the_update_waits_for_the_window_to_be_active() {
    let w = World::start("a110", &["Doc"], &[]);
    let changed = w.menus_changed();
    w.frame(1).list(&[FIND]);
    w.frame(1).set_active(false);
    let started = Instant::now();
    w.focus(OTHER_APP, 1);
    std::thread::sleep(Duration::from_millis(300));
    w.frame(1).set_active(true);
    changed.recv_timeout(LATE).unwrap_or_else(|_| panic!("no update\n{}", w.log()));
    assert!(started.elapsed() >= Duration::from_millis(300), "{:?}\n{}", started.elapsed(), w.log());
    assert!(w.log().contains("for :1.0:/f0: focus Some(\":1.0:/f0\")"), "{}", w.log());
    assert!(w.log().contains("the AT-SPI reads change the frame (step harvest)"), "{}", w.log());
    w.focus(OTHER_APP, 1);
    assert!(find_offered(&w), "{}", w.log());
}
