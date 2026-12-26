//! A harvest that ends after its FocusChanged stopped waiting for it, with
//! a real snake on private buses (`a11y_fake::slow_harvest`): the bar is
//! read again (MenusChanged) once, while that focus is current and on
//! step 5, and not after focus moved on (review M1b-9 (a)). With AT-SPI
//! in use, the refetch it asks for is served from the focus's AT-SPI
//! reads, as after their own update, and reads nothing again (R4-1).

mod a11y_fake;
mod bus_support;

use std::time::Duration;

use a11y_fake::slow_harvest::SlowHarvest;
use a11y_fake::*;

const SLOW_APP: &str = "org.example.A11ySlowHarvest";
const OTHER_APP: &str = "org.example.A11yOther";

#[test]
fn a_late_harvest_refreshes_the_bar_of_its_focus_once() {
    // AT-SPI off: the focus has no read of its own to update the bar.
    let mut w = World::start("lh", &["Doc"], &[]);
    w.a11y_off();
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    let changed = w.menus_changed();
    w.focus(SLOW_APP, 1);
    assert!(w.log().contains(&format!("harvest of {SLOW_APP} not ready: step 5 for now")), "{}", w.log());
    assert_eq!(count(&changed, Duration::from_millis(300)), 0, "{}", w.log());
    slow.release();
    assert_eq!(count(&changed, Duration::from_millis(1500)), 1, "{}", w.log());
    assert!(w.log().contains("ready after the bar was built: emitting MenusChanged"), "{}", w.log());
}

#[test]
fn a_late_harvest_after_focus_moved_on_raises_nothing() {
    let mut w = World::start("lhm", &["Doc", "Other"], &[]);
    w.a11y_off();
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    let changed = w.menus_changed();
    w.focus(SLOW_APP, 1);
    w.focus(OTHER_APP, 2);
    slow.release();
    assert_eq!(count(&changed, Duration::from_millis(1500)), 0, "{}", w.log());
    assert!(!w.log().contains("ready after the bar was built"), "{}", w.log());
}

/// With AT-SPI in use, the focus's read updates the bar first (the app is
/// found: the GTK convention), and the refetch is served from it. The late
/// harvest's MenusChanged asks for another refetch: served from the same
/// reads, with no new walk and no update of its own after it.
#[test]
fn the_refetch_after_a_late_harvest_reads_nothing_again() {
    let w = World::start("lha", &["Doc"], &[]);
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    let changed = w.menus_changed();
    w.focus_and_refetch(&changed, SLOW_APP, 1, Duration::from_millis(1500));
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
    slow.release();
    assert_eq!(count(&changed, Duration::from_millis(1500)), 1, "{}", w.log());
    assert!(w.log().contains("ready after the bar was built: emitting MenusChanged"), "{}", w.log());
    w.focus(SLOW_APP, 1);
    assert_eq!(w.logged("the refetch snake asked for: using the focus's AT-SPI reads"), 2, "{}", w.log());
    assert_eq!(count(&changed, Duration::from_millis(1500)), 0, "{}", w.log());
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
}

/// The harvest ends while the focus's read still runs (the window is not
/// active yet): its refetch is the same focus, reads nothing, and the read
/// then updates that refetch's bar.
#[test]
fn a_late_harvest_before_the_reads_land_starts_no_second_read() {
    let w = World::start("lhb", &["Doc"], &[]);
    let slow = SlowHarvest::install(&w.session.home(), SLOW_APP);
    let changed = w.menus_changed();
    w.frame(1).set_active(false);
    w.focus(SLOW_APP, 1);
    slow.release();
    assert_eq!(count(&changed, Duration::from_millis(400)), 1, "{}", w.log());
    w.focus(SLOW_APP, 1);
    assert!(w.log().contains("the refetch snake asked for: the focus's AT-SPI reads still run"), "{}", w.log());
    // The read lands (after A1's 1 s wait) and updates the refetch's bar.
    assert_eq!(count(&changed, Duration::from_millis(2500)), 1, "{}", w.log());
    w.focus(SLOW_APP, 1);
    assert_eq!(w.logged("[atspi] walked"), 1, "{}", w.log());
    assert_eq!(w.logged("[gtk3] read"), 1, "{}", w.log());
}
