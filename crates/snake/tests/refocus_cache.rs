//! B1-13 (R4-2) with a real snake and a fake AT-SPI app on private buses
//! (`a11y_fake`): a window's first focus walks it; a refocus is answered
//! from the cached nodes and walked again in the background, and the
//! walk's update, when it finds actions the answer did not have, is the
//! second and last for that focus. The test plays the extension: every
//! MenusChanged is followed by a refetch (FocusChanged for the same
//! window), which reads nothing itself.

mod a11y_fake;
mod bus_support;

use std::sync::mpsc::Receiver;
use std::time::Duration;

use a11y_fake::*;

const APP: &str = "org.example.Refocus";
const OTHER_APP: &str = "org.example.RefocusOther";
const CURATED_APP: &str = "org.example.RefocusCurated";
const CURATED: &str = r#"{"format": 2, "menus": [
    {"role": "file", "label": "File", "items": [
        {"label": "Save", "accel": "<Primary>s", "sources": [{"action": "doc.save"}]}]}
]}"#;

/// An action the layout table places (Edit: Find…): listed, it makes the
/// window a step-4 one.
const FIND: &str = "page.begin-search";
/// No MenusChanged for this long: the focus is settled.
const QUIET: Duration = Duration::from_millis(800);

fn find_offered(w: &World) -> bool {
    ids(&w.open("k:edit")).contains(&format!("a:{FIND}"))
}

/// Focuses window `window_id` as `app_id`, then refetches on every
/// MenusChanged until `QUIET`, as the extension does. How many came.
/// More than two is an update loop (R4-1 allows two per focus): it fails
/// rather than goes on.
fn focus_settled(w: &World, changed: &Receiver<()>, app_id: &str, window_id: u32) -> usize {
    w.focus(app_id, window_id);
    let mut n = 0;
    while changed.recv_timeout(QUIET).is_ok() {
        n += 1;
        assert!(
            n <= 2,
            "an update loop: {n} MenusChanged for one focus\n{}",
            w.log()
        );
        w.focus(app_id, window_id);
    }
    n
}

fn world(tag: &str) -> (World, Receiver<()>) {
    let w = World::start(tag, &["Doc", "Other"], &[(CURATED_APP, CURATED)]);
    for f in &w.frames {
        f.list(&["foo.bar"]);
    }
    let changed = w.menus_changed();
    (w, changed)
}

#[test]
fn a_refocus_is_answered_from_the_cache_and_the_walk_after_it_updates_once() {
    let (w, changed) = world("b113");
    // First focus: a walk, and no background walk after it.
    assert_eq!(focus_settled(&w, &changed, APP, 1), 1, "{}", w.log());
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
    focus_settled(&w, &changed, OTHER_APP, 2);
    assert!(!w.log().contains("background walk"), "{}", w.log());

    // A search bar built on demand, after the walk.
    w.add_child(1, &[FIND], Duration::from_millis(150));
    let (walked, read) = (
        w.logged("[atspi] walked"),
        w.logged("[atspi] menu-open read"),
    );
    // The answer (step 5, the app found: one update), then the walk that
    // finds the search bar (step 4: the second update). No more.
    assert_eq!(focus_settled(&w, &changed, APP, 1), 2, "{}", w.log());
    assert_eq!(
        w.logged("[atspi] menu-open read"),
        read + 1,
        "the answer, from the cache\n{}",
        w.log()
    );
    assert_eq!(
        w.logged("[atspi] walked"),
        walked + 1,
        "one walk: the background one\n{}",
        w.log()
    );
    assert!(
        w.log().contains("[atspi] background walk of"),
        "{}",
        w.log()
    );
    assert!(
        w.log()
            .contains("the AT-SPI reads change the frame (step harvest)"),
        "{}",
        w.log()
    );
    assert!(find_offered(&w), "{}", w.log());
    assert_eq!(w.activate(&format!("a:{FIND}"), FIND), "");
}

#[test]
fn a_walk_that_finds_nothing_new_sends_no_second_update() {
    let (w, changed) = world("b113s");
    focus_settled(&w, &changed, APP, 1);
    focus_settled(&w, &changed, OTHER_APP, 2);
    assert_eq!(focus_settled(&w, &changed, APP, 1), 1, "{}", w.log());
    assert!(
        w.log()
            .contains("the background walk found the same actions"),
        "{}",
        w.log()
    );
}

/// The walk ends after focus moved on: nothing is sent for it.
#[test]
fn the_walk_s_update_is_dropped_once_focus_moved_on() {
    let (w, changed) = world("b113m");
    focus_settled(&w, &changed, APP, 1);
    focus_settled(&w, &changed, OTHER_APP, 2);
    w.add_child(1, &[FIND], Duration::from_millis(200));
    w.focus(APP, 1);
    changed
        .recv_timeout(QUIET)
        .unwrap_or_else(|_| panic!("no update for the answer\n{}", w.log()));
    w.focus(APP, 1);
    // A curated menu, whose reads never change the bar.
    w.focus(CURATED_APP, 2);
    assert_eq!(
        count(&changed, Duration::from_millis(1500)),
        0,
        "{}",
        w.log()
    );
    assert!(
        w.log().contains("[atspi] background walk of"),
        "{}",
        w.log()
    );
    assert!(
        w.log()
            .contains("the AT-SPI reads came after focus moved on"),
        "{}",
        w.log()
    );
    // The walk replaced the cache entry all the same: the next focus's
    // answer, from the cache, has the search bar.
    assert_eq!(focus_settled(&w, &changed, APP, 1), 1, "{}", w.log());
    assert!(find_offered(&w), "{}", w.log());
}
