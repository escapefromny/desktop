//! B1-2: what bounds the first FocusChanged reply for an app with no
//! exported menu. None of these waits is a fixed budget: each ends as
//! soon as what it waits for answers, and only a slow source runs it to
//! its bound.
//!
//! - an app that answers: a few ms;
//! - a busy app's DescribeAll (the step 5 standard menu): APP_CALL_TIMEOUT
//!   (250 ms), after which the item falls back to its keystroke;
//! - a harvest still running: FOCUS_WAIT (500 ms), then step 5 and a
//!   late-harvest MenusChanged (M1b-6);
//! - both: one after the other (resolution, then the standard menu).
//!
//! The AT-SPI focus reads (250 ms) run alongside the harvest wait, so they
//! add nothing past it (`atspi_slow_app.rs` covers them).

mod a11y_fake;
mod bus_support;
mod fake_app;

use std::time::Duration;

use a11y_fake::slow_harvest::SlowHarvest;
use bus_support::*;
use fake_app::actions::*;
use fake_app::busy::timed;
use fake_app::client::*;
use fake_app::{APP_PATH, WIN_PATH};

const APP: &str = "org.example.FirstReply";

fn setup(tag: &str) -> (Bus, Snake, ActionsApp, Client) {
    let bus = Bus::new(tag);
    let snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = ActionsApp::new(&bus.address, vec![("app.quit", action(true, "", None))]);
    let c = Client {
        conn: bus.connect(),
    };
    (bus, snake, app, c)
}

/// FocusChanged for `APP`, with its action groups when `app` is given.
fn first_reply(c: &Client, app: Option<&ActionsApp>) -> Duration {
    let name = app.map(|a| a.unique_name()).unwrap_or_default();
    let w = Window {
        app_id: APP,
        window_id: 1,
        bus_name: &name,
        app_actions_path: if app.is_some() { APP_PATH } else { "" },
        win_actions_path: if app.is_some() { WIN_PATH } else { "" },
        ..Window::default()
    };
    let (reply, took) = timed(|| c.focus(&w));
    assert_eq!(top_ids(&reply)[0], "k:app", "{reply}");
    eprintln!("first reply: {took:?}");
    took
}

fn within(took: Duration, low: u64, high: u64) {
    assert!(
        took >= Duration::from_millis(low) && took < Duration::from_millis(high),
        "{took:?} not in [{low}, {high}) ms"
    );
}

#[test]
fn an_app_that_answers_gets_its_first_reply_at_once() {
    let (_bus, _snake, app, c) = setup("first-quick");
    within(first_reply(&c, None), 0, 200);
    within(first_reply(&c, Some(&app)), 0, 200);
}

#[test]
fn a_busy_app_s_describe_all_bounds_it_at_250_ms() {
    let (_bus, _snake, app, c) = setup("first-busy");
    app.set_delay(2000);
    within(first_reply(&c, Some(&app)), 240, 500);
}

#[test]
fn a_running_harvest_bounds_it_at_500_ms() {
    let (bus, _snake, app, c) = setup("first-harvest");
    let slow = SlowHarvest::install(&bus.home(), APP);
    within(first_reply(&c, None), 490, 800);
    // Both: the harvest wait, then the standard menu's DescribeAll.
    app.set_delay(2000);
    within(first_reply(&c, Some(&app)), 730, 1100);
    slow.release();
}
