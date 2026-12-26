//! S1-10: when the bar's read of an app's exported menu times out (S1-9),
//! snake keeps waiting, up to 5 s, for the late reply. If it comes while
//! the same focus is current, snake emits MenusChanged, and the
//! extension's refetch (FocusChanged again) gets the app's menus. If focus
//! moved on, or the cap passed, nothing is emitted. One signal per slow
//! focus, a refetch that times out again does not wait again, and a frame
//! menu opened meanwhile never waits (the bar is not its business).

mod bus_support;
mod fake_app;

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use bus_support::*;
use fake_app::busy::*;
use fake_app::client::*;
use fake_app::*;

/// snake's LATE_REPLY_CAP.
const CAP: Duration = Duration::from_secs(5);
/// Time for a signal to reach the test after the app answered.
const SETTLE: Duration = Duration::from_millis(1500);

/// Fields drop in order: the client and app, then snake, then the bus.
struct Setup {
    c: Client,
    changed: Receiver<()>,
    app: GMenuApp,
    name: String,
    _snake: Snake,
    _bus: Bus,
}

fn setup(tag: &str) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake();
    bus.wait_owned(SNAKE);
    let menus = vec![(0, 0, vec![submenu("_Tools", 1, 0)]), (1, 0, vec![item("Frob", "app.frob")])];
    let app = GMenuApp::new(&bus.address, menus, &[("app.frob", true, None)]);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    let name = app.unique_name();
    Setup { c, changed, app, name, _snake: snake, _bus: bus }
}

fn window(name: &str) -> Window<'_> {
    Window {
        app_id: "org.example.Late",
        bus_name: name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    }
}

/// Focus while the app's Start blocks for `ms`: the baseline frame, in time.
fn focus_slow(s: &Setup, ms: u64) {
    s.app.set_start_block(ms);
    let (reply, took) = timed(|| s.c.focus(&window(&s.name)));
    assert!(took < BOUND, "FocusChanged took {took:?}");
    assert_eq!(top_ids(&reply), BARE);
}

/// How many MenusChanged arrive within `d`.
fn count(changed: &Receiver<()>, d: Duration) -> usize {
    let deadline = Instant::now() + d;
    let mut n = 0;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if changed.recv_timeout(left).is_ok() {
            n += 1;
        }
    }
    n
}

/// Waits up to `limit` for the app to log `line` (it answered the Start
/// before it, which is the late reply).
fn wait_logged(log: &Log, line: &str, limit: Duration) {
    let deadline = Instant::now() + limit;
    while !log.lock().unwrap().iter().any(|l| l == line) {
        assert!(Instant::now() < deadline, "never logged {line:?}: {:?}", log.lock().unwrap());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The extension's refetch shows the app's own menu.
fn refetch_has_tools(s: &Setup) {
    let reply = s.c.focus(&window(&s.name));
    assert_eq!(top_labels(&reply)[4], "Tools", "{reply}");
    assert_eq!(entry(&s.c.open("k:other:0"), "Frob")["id"], "g:app.frob");
}

#[test]
fn a_late_reply_for_the_current_focus_raises_menus_changed_once() {
    let s = setup("late-same");
    let start = Instant::now();
    focus_slow(&s, BUSY_MS);
    // Answered late, the app is quick again.
    s.app.set_start_block(0);
    s.changed.recv_timeout(Duration::from_millis(BUSY_MS) + SETTLE).expect("no MenusChanged after the late reply");
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(BUSY_MS - 100), "MenusChanged before the app answered: {took:?}");
    refetch_has_tools(&s);
    assert_eq!(count(&s.changed, SETTLE), 0, "more than one MenusChanged");
    wait_every_start_ended(&s.app.log);
}

#[test]
fn no_menus_changed_when_focus_moved_before_the_late_reply() {
    let s = setup("late-moved");
    focus_slow(&s, BUSY_MS);
    let other = Window { app_id: "org.example.Other", ..Window::default() };
    assert_eq!(top_ids(&s.c.focus(&other)), BARE);
    s.app.set_start_block(0);
    // The app answered the Start before it took this End.
    wait_logged(&s.app.log, "End [0]", Duration::from_secs(5));
    assert_eq!(count(&s.changed, SETTLE), 0, "MenusChanged for a focus that moved on");
}

#[test]
fn no_menus_changed_when_the_app_answers_after_the_cap() {
    let s = setup("late-cap");
    let busy = CAP + Duration::from_millis(1500);
    focus_slow(&s, busy.as_millis() as u64);
    s.app.set_start_block(0);
    wait_logged(&s.app.log, "End [0]", busy + Duration::from_secs(3));
    assert_eq!(count(&s.changed, SETTLE), 0, "MenusChanged after the cap");
    // Nothing is left waiting: a new focus reads the app as usual.
    let reply = focus_until_answered(&s.c, &window(&s.name));
    assert_eq!(top_labels(&reply)[4], "Tools");
    assert_eq!(count(&s.changed, SETTLE), 0);
    wait_every_start_ended(&s.app.log);
}

#[test]
fn repeated_reads_during_one_slow_spell_raise_one_menus_changed() {
    let s = setup("late-repeat");
    focus_slow(&s, BUSY_MS);
    focus_slow(&s, BUSY_MS);
    for _ in 0..2 {
        let (items, took) = timed(|| s.c.open("k:file"));
        assert!(took < BOUND, "OpenSubmenu took {took:?}");
        assert!(labels(&items).contains(&"Close Window".to_string()));
    }
    focus_slow(&s, BUSY_MS);
    s.app.set_start_block(0);
    wait_every_start_ended(&s.app.log);
    assert_eq!(count(&s.changed, SETTLE), 1, "one MenusChanged for one slow spell");
    refetch_has_tools(&s);
    assert_eq!(count(&s.changed, SETTLE), 0);
}

#[test]
fn a_refetch_that_times_out_again_does_not_wait_again() {
    let s = setup("late-loop");
    focus_slow(&s, BUSY_MS);
    s.changed.recv_timeout(Duration::from_millis(BUSY_MS) + SETTLE).expect("no MenusChanged after the late reply");
    // Still slow: the refetch times out too, and its late reply raises
    // nothing, so an always-slow app cannot keep the bar refetching.
    focus_slow(&s, BUSY_MS);
    s.app.set_start_block(0);
    wait_every_start_ended(&s.app.log);
    assert_eq!(count(&s.changed, SETTLE), 0, "the refetch waited again");
    // The next focus of the app is read, and waits, as usual.
    refetch_has_tools(&s);
}

#[test]
fn a_frame_menu_opened_while_the_app_is_busy_raises_nothing() {
    let s = setup("late-open");
    refetch_has_tools(&s);
    s.app.set_start_block(BUSY_MS);
    let (items, took) = timed(|| s.c.open("k:other:0"));
    assert!(took < BOUND, "OpenSubmenu took {took:?}");
    assert!(!labels(&items).contains(&"Frob".to_string()), "{items:?}");
    s.app.set_start_block(0);
    wait_every_start_ended(&s.app.log);
    // The bar already has the app's menus: a late reply for a menu that
    // was opened does not rebuild it.
    assert_eq!(count(&s.changed, SETTLE), 0, "MenusChanged for an opened menu's late reply");
}

#[test]
fn a_late_dbusmenu_layout_raises_menus_changed_and_the_refetch_has_the_menus() {
    let bus = Bus::new("late-dm");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let tree = node(0, "", &[], vec![
        node(1, "_File", &[], vec![node(10, "_Save", &["Control", "s"], vec![])]),
        node(3, "_Werkzeuge", &[], vec![node(30, "Frob", &[], vec![])]),
    ]);
    let app = DbusmenuApp::new(&bus.address, tree);
    app.register(5);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    let w = Window { app_id: "org.example.LateDm", window_id: 5, ..Window::default() };

    app.set_layout_block(BUSY_MS);
    let (reply, took) = timed(|| c.focus(&w));
    assert!(took < BOUND, "FocusChanged took {took:?}");
    assert_eq!(top_ids(&reply), BARE);
    app.set_layout_block(0);
    changed.recv_timeout(Duration::from_millis(BUSY_MS) + SETTLE).expect("no MenusChanged after the late GetLayout");
    let reply = c.focus(&w);
    assert_eq!(top_labels(&reply)[4], "Werkzeuge", "{reply}");
    assert_eq!(entry(&c.open("k:file"), "Save")["id"], "d:10");
    assert_eq!(count(&changed, SETTLE), 0, "more than one MenusChanged");
}
