//! S1-9, S1-12: a dbusmenu app that blocks its whole connection on any one
//! of the calls snake makes while it builds a menu cannot hold up the bar.
//! Focus primes with AboutToShow(0), GetLayout(0, 1), then AboutToShow and
//! Event("opened") on each top-level submenu, and reads GetLayout(0, -1);
//! opening a submenu sends AboutToShow, Event("opened") and GetLayout on
//! it. Each test blocks one of those calls, after the ones before it in the
//! sequence have answered, and checks that snake gave up on it in time.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::busy::*;
use fake_app::client::*;
use fake_app::*;

fn tree() -> Node {
    node(0, "", &[], vec![
        node(1, "_File", &[], vec![node(10, "_Save", &["Control", "s"], vec![])]),
        node(3, "_Werkzeuge", &[], vec![node(30, "Frob", &[], vec![])]),
    ])
}

/// Fields drop in order: the client and app, then snake, then the bus.
struct Setup {
    c: Client,
    app: DbusmenuApp,
    _snake: Snake,
    _bus: Bus,
}

fn setup(name: &str) -> Setup {
    let bus = Bus::new(name);
    let snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = DbusmenuApp::new(&bus.address, tree());
    app.register(5);
    let c = Client { conn: bus.connect() };
    Setup { c, app, _snake: snake, _bus: bus }
}

const WINDOW: Window = Window {
    app_id: "org.example.BusyDm",
    window_id: 5,
    bus_name: "",
    menubar_path: "",
    app_actions_path: "",
    win_actions_path: "",
};

/// Focus while `method` (on `id`, or on every id) blocks: the bar is the
/// baseline frame, in time, after snake reached the blocked call (`seen`).
/// Once the app answers again, its menus come back and what is sent runs.
fn focus_while_blocked(name: &str, method: Method, id: Option<i32>, seen: &str) {
    let s = setup(name);
    s.app.set_block(method, id, BUSY_MS);
    let (reply, took) = timed(|| s.c.focus(&WINDOW));
    assert!(took < BOUND, "FocusChanged took {took:?}");
    assert_eq!(top_ids(&reply), BARE);
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert!(s.app.log.lock().unwrap().iter().any(|l| l == seen), "{:?}", s.app.log);
    s.c.activate("d:10", "10");

    s.app.set_block(method, None, 0);
    let reply = focus_until_answered(&s.c, &WINDOW);
    assert_eq!(top_labels(&reply)[4], "Werkzeuge");
    assert_eq!(entry(&s.c.open("k:file"), "Save")["id"], "d:10");
    s.c.activate("d:10", "10");
    wait_log(&s.app.log, "Event 10 clicked");
    assert_eq!(logged(&s.app.log, "Event 10"), ["Event 10 clicked"]);
}

#[test]
fn focus_when_get_layout_blocks() {
    focus_while_blocked("busy-dm-gl", Method::GetLayout, None, "GetLayout 0");
}

#[test]
fn focus_when_the_roots_about_to_show_blocks() {
    focus_while_blocked("busy-dm-ats0", Method::AboutToShow, Some(0), "AboutToShow 0");
}

#[test]
fn focus_when_a_top_level_menus_about_to_show_blocks() {
    focus_while_blocked("busy-dm-ats1", Method::AboutToShow, Some(1), "AboutToShow 1");
}

#[test]
fn focus_when_a_top_level_menus_opened_event_blocks() {
    focus_while_blocked("busy-dm-ev1", Method::Event, Some(1), "Event 1 opened");
}

/// Opens d:3 after a focus that answered, while `method` blocks on 3: it
/// opens empty, in time, after snake reached the blocked call (`seen`),
/// and fills in again once the app answers.
fn open_while_blocked(name: &str, method: Method, seen: &str) {
    let s = setup(name);
    let reply = s.c.focus(&WINDOW);
    assert_eq!(top_labels(&reply)[4], "Werkzeuge");
    assert_eq!(labels(&s.c.open("d:3")), ["Frob"]);

    s.app.set_block(method, Some(3), BUSY_MS);
    let before = s.app.log.lock().unwrap().len();
    let (items, took) = timed(|| s.c.open("d:3"));
    assert!(took < BOUND, "OpenSubmenu(d:3) took {took:?}");
    assert!(items.is_empty(), "{items:?}");
    let after = s.app.log.lock().unwrap()[before..].to_vec();
    assert!(after.iter().any(|l| l == seen), "{after:?}");

    s.app.set_block(method, None, 0);
    assert_eq!(labels(&open_until_answered(&s.c, "d:3")), ["Frob"]);
}

#[test]
fn a_submenu_opens_empty_in_time_when_its_about_to_show_blocks() {
    open_while_blocked("busy-dm-sats", Method::AboutToShow, "AboutToShow 3");
}

#[test]
fn a_submenu_opens_empty_in_time_when_its_opened_event_blocks() {
    open_while_blocked("busy-dm-sev", Method::Event, "Event 3 opened");
}

#[test]
fn a_submenu_opens_empty_in_time_when_its_get_layout_blocks() {
    open_while_blocked("busy-dm-sgl", Method::GetLayout, "GetLayout 3");
}

/// The original S1-9 case: GetLayout blocks on every id; the frame menus
/// and the app's own submenu all open in time and without the app's items.
#[test]
fn a_dbusmenu_app_whose_get_layout_blocks_gets_the_baseline_frame_in_time() {
    let s = setup("busy-dm");
    let c = &s.c;

    s.app.set_layout_block(BUSY_MS);
    let (reply, took) = timed(|| c.focus(&WINDOW));
    assert!(took < BOUND, "FocusChanged took {took:?}");
    assert_eq!(top_ids(&reply), BARE);
    assert!(reply.get("source_empty").is_none(), "{reply}");

    for id in ["k:file", "k:app", "k:other:0"] {
        let (items, took) = timed(|| c.open(id));
        assert!(took < BOUND, "OpenSubmenu({id}) took {took:?}");
        assert!(!labels(&items).contains(&"Save".to_string()), "{id}: {items:?}");
    }
    let (nested, took) = timed(|| c.open("d:3"));
    assert!(took < BOUND, "OpenSubmenu(d:3) took {took:?}");
    assert!(nested.is_empty(), "{nested:?}");
    c.activate("d:10", "10");

    s.app.set_layout_block(0);
    let reply = focus_until_answered(c, &WINDOW);
    assert_eq!(top_labels(&reply)[4], "Werkzeuge");
    let file = c.open("k:file");
    assert_eq!(entry(&file, "Save")["id"], "d:10");
    c.activate("d:10", "10");
    wait_log(&s.app.log, "Event 10 clicked");
    let clicks: Vec<_> = s.app.log.lock().unwrap().iter().filter(|l| l.ends_with("clicked")).cloned().collect();
    assert_eq!(clicks, ["Event 10 clicked"]);
}
