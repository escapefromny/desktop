//! An empty export over a window whose AT-SPI reads change the frame
//! (review R-B, RB3-1), with a real snake, a fake AT-SPI app and a fake
//! GMenu app on private buses, and the extension's retry and refresh rules
//! (`extension/src/global-menu/focus.ts`, `index.ts`). A fall-through is as
//! if the app exported nothing, so its reply asks for no retries; the
//! reads' update refreshes the bar once, and then all is quiet. Before,
//! every reply asked for a retry, every MenusChanged refresh reset the
//! extension's retry count, and every retry started reads that raised
//! MenusChanged again, for as long as the window kept the focus.

mod a11y_fake;
mod bus_support;
mod fake_app;

use std::sync::mpsc::Receiver;
use std::time::Duration;

use a11y_fake::*;
use fake_app::{GMenuApp, MENUBAR};
use serde_json::Value as Json;

const APP_ID: &str = "org.example.EmptyExport";
/// An action the layout table places (Edit: Find…): listed, it makes the
/// window a step-4 one once AT-SPI has read it.
const FIND: &str = "page.begin-search";
const FELL_THROUGH: &str = "the exported menu has no items: resolving as if the app exported none";

/// The extension's rules (focus.ts): a reply with no items, or with
/// `source_empty`, is asked again 2 s later, at most 5 times running.
const RETRY_AFTER: Duration = Duration::from_secs(2);
const MAX_RETRIES: usize = 5;
/// index.ts: a MenusChanged refreshes after 250 ms of quiet.
const DEBOUNCE: Duration = Duration::from_millis(250);
/// With no retry due, how long to wait for a MenusChanged before the bar
/// counts as settled (an AT-SPI read lands within 1 s here).
const SETTLED: Duration = Duration::from_millis(2500);
/// Far more FocusChanged calls than one focus needs: the loop's bound.
const CAP: usize = 8;

fn needs_retry(reply: &Json) -> bool {
    reply["items"].as_array().is_none_or(|i| i.is_empty()) || reply["source_empty"] == true
}

/// What one focus of the window gave, run by the extension's rules.
#[derive(Debug)]
struct Run {
    replies: Vec<Json>,
    menus_changed: usize,
    settled: bool,
}

/// Focuses with `focus`, then retries and refreshes as the extension does
/// until the bar settles or `CAP` calls were made. A MenusChanged cancels
/// the retry due and resets the retry count (the refresh is a new focus to
/// the extension: `lastFocus = null`).
fn run(changed: &Receiver<()>, focus: impl Fn() -> Json) -> Run {
    let mut run = Run { replies: vec![], menus_changed: 0, settled: false };
    let mut retries = 0;
    while run.replies.len() < CAP {
        let reply = focus();
        let retry = needs_retry(&reply) && retries < MAX_RETRIES;
        run.replies.push(reply);
        match changed.recv_timeout(if retry { RETRY_AFTER } else { SETTLED }) {
            Ok(()) => {
                std::thread::sleep(DEBOUNCE);
                run.menus_changed += 1 + changed.try_iter().count();
                retries = 0;
            }
            Err(_) if retry => retries += 1,
            Err(_) => {
                run.settled = true;
                break;
            }
        }
    }
    run
}

fn find_offered(w: &World) -> bool {
    ids(&w.open("k:edit")).contains(&format!("a:{FIND}"))
}

#[test]
fn an_empty_export_over_changing_atspi_reads_settles() {
    let w = World::start("eel", &["Doc"], &[]);
    w.frame(1).list(&[FIND]);
    let app = GMenuApp::new(&w.session.address, vec![(0, 0, vec![])], &[]);
    let name = app.unique_name();
    let changed = w.menus_changed();
    let got = run(&changed, || w.focus_exported(APP_ID, 1, &name, MENUBAR));
    let log = w.log();
    assert!(got.settled, "never settled in {CAP} calls: {} MenusChanged\n{log}", got.menus_changed);
    // The reads' update (R4-1: two updates at most for one focus).
    assert!((1..=2).contains(&got.menus_changed), "{got:?}\n{log}");
    assert!(got.replies.len() <= 3, "{got:?}\n{log}");
    for reply in &got.replies {
        assert!(reply.get("source_empty").is_none(), "a fall-through asked for retries: {reply}\n{log}");
    }
    // The settled bar is the reads' frame: step 4, Find placed.
    assert!(find_offered(&w), "{log}");
    // Logged once per FocusChanged, so a bounded number of times.
    assert_eq!(w.logged(FELL_THROUGH), got.replies.len(), "{log}");
    // And the export is still watched for its fill, with one subscription.
    assert_eq!(app.subscriptions(0), 1, "{:?}", app.log.lock().unwrap());
}

/// The same window with no export at all settles the same way: the
/// fall-through is no worse and no busier.
#[test]
fn the_same_window_with_no_export_settles_alike() {
    let w = World::start("een", &["Doc"], &[]);
    w.frame(1).list(&[FIND]);
    let changed = w.menus_changed();
    let got = run(&changed, || w.focus(APP_ID, 1));
    assert!(got.settled, "{got:?}\n{}", w.log());
    assert!((1..=2).contains(&got.menus_changed), "{got:?}\n{}", w.log());
    assert!(find_offered(&w), "{}", w.log());
}
