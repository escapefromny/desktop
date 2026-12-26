//! The watch on an empty export (gtk4-inject-r3 G2, review R-B), end to
//! end with a real snake and fake apps on a private bus. While the focus
//! falls through, only the focused exporter's own menubar raises a
//! refresh (RB3-2: its sender and path); its held subscription covers the
//! groups the menubar links, and is ended even when the app answers its
//! Start late; and a fill that lands before the watch is in place still
//! refreshes once, with no retries asked of the extension (RB3-1).

mod bus_support;
mod empty_export_support;
mod fake_app;
mod harvest_support;

use std::time::Duration;

use bus_support::*;
use empty_export_support::*;
use fake_app::client::*;
use fake_app::*;

/// Long enough for a stray MenusChanged to arrive.
const QUIET: Duration = Duration::from_millis(500);
const SOON: Duration = Duration::from_secs(5);

/// Snake, the client, and an empty GMenu export the focus fell through,
/// with snake subscribed to it and nothing pending.
fn fallen_through(tag: &str, menus: Vec<Menu>) -> (Bus, tempfile::TempDir, Snake, GMenuApp, Client, std::sync::mpsc::Receiver<()>) {
    let bus = Bus::new(tag);
    let root = tempfile::tempdir().unwrap();
    let snake = snake_in(&bus, root.path());
    let app = app(&bus, menus);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    assert_harvest(&c, &focus(&c, &app), &bus);
    wait_until("snake subscribes", || app.subscriptions(0) == 1);
    assert!(!got_one(&changed, QUIET), "MenusChanged with nothing changed\n{}", bus.snake_out());
    (bus, root, snake, app, c, changed)
}

#[test]
fn another_apps_menubar_changing_raises_nothing() {
    let (bus, _root, _snake, app, c, changed) = fallen_through("ew-sender", vec![(0, 0, vec![])]);
    // Another instance, its menubar at the same path, changes.
    let other = fake_app::GMenuApp::new(&bus.address, gadgets(), &[]);
    other.emit_menus_changed(MENUBAR, vec![(0, 0, 0, 0, vec![submenu("_Gadgets", 1, 0)])]);
    assert!(!got_one(&changed, QUIET), "another app's Changed refreshed\n{}", bus.snake_out());
    // The focused app's own fill still does.
    assert!(app.set_menus(gadgets()));
    assert!(got_one(&changed, SOON), "no MenusChanged\n{}", bus.snake_out());
    assert_exported(&c, &focus(&c, &app), &bus);
}

#[test]
fn another_menu_of_the_same_app_changing_raises_nothing() {
    let (bus, _root, _snake, app, c, changed) = fallen_through("ew-path", vec![(0, 0, vec![])]);
    // Its app menu, or a window's menu, at another path.
    for path in [APP_PATH, WIN_PATH] {
        app.emit_menus_changed(path, vec![(0, 0, 0, 0, vec![submenu("_Gadgets", 1, 0)])]);
    }
    assert!(!got_one(&changed, QUIET), "another menu's Changed refreshed\n{}", bus.snake_out());
    assert!(app.set_menus(gadgets()));
    assert!(got_one(&changed, SOON), "no MenusChanged\n{}", bus.snake_out());
    assert_exported(&c, &focus(&c, &app), &bus);
}

#[test]
fn a_start_answered_late_is_still_ended() {
    let bus = Bus::new("ew-late");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = app(&bus, vec![(0, 0, vec![])]);
    // The read on focus answers at once (one Start); the watch's Start
    // blocks the app past the 250 ms bound.
    app.set_start_block_from(2, 800);
    let c = Client { conn: bus.connect() };
    // The harvest's frame (no menu opened: the app is busy).
    assert_eq!(top_labels(&focus(&c, &app)), HARVESTED, "{}", bus.snake_out());
    assert_eq!(logged(&bus, FELL_THROUGH), 1, "{}", bus.snake_out());
    wait_until("the watch's Start times out", || bus.snake_out().contains("[fill-watch] Start([0]) timed out"));
    // Focus moves to a window with no export while the app is still busy.
    c.focus(&Window { app_id: "org.example.Nothing", ..Window::default() });
    wait_until("the app answers both", || calls(&app, "Start") == 2 && calls(&app, "End") == 2);
    std::thread::sleep(QUIET);
    assert_eq!(app.subscriptions(0), 0, "{:?}\n{}", app.log.lock().unwrap(), bus.snake_out());
    assert_eq!(calls(&app, "Start"), calls(&app, "End"), "{:?}", app.log.lock().unwrap());
}

#[test]
fn the_linked_groups_are_held_and_a_fill_in_place_refreshes() {
    let (bus, _root, _snake, app, c, changed) = fallen_through("ew-linked", hollow_gadgets());
    wait_until("snake subscribes to the menu's group", || app.subscriptions(1) == 1);
    // The app fills the menu it already linked, in place: only group 1
    // changes.
    let filled = vec![(0, 0, vec![submenu("_Gadgets", 1, 0)]), (1, 0, vec![item("Frob", "app.frob")])];
    assert!(app.set_group(1, filled), "nobody subscribed to group 1: {:?}", app.log.lock().unwrap());
    assert!(got_one(&changed, SOON), "no MenusChanged\n{}", bus.snake_out());
    assert_exported(&c, &focus(&c, &app), &bus);
    wait_until("both subscriptions end", || app.subscriptions(0) == 0 && app.subscriptions(1) == 0);
}

/// The fill lands after snake read the export on focus and before its
/// watch subscribed, so the app sent no Changed: the watch's own Start
/// sees the items and refreshes, once.
#[test]
fn a_fill_before_the_watch_subscribes_refreshes_once() {
    let cases: [(&str, Vec<Menu>); 2] = [
        ("the top level", vec![(0, 0, vec![])]),
        ("a linked menu", hollow_gadgets()),
    ];
    for (n, (what, empty)) in cases.into_iter().enumerate() {
        let bus = Bus::new(&format!("ew-race{n}"));
        let root = tempfile::tempdir().unwrap();
        let _snake = snake_in(&bus, root.path());
        let app = app(&bus, empty);
        app.fill_after_next_end(gadgets());
        let c = Client { conn: bus.connect() };
        let changed = c.menus_changed();
        let reply = focus(&c, &app);
        assert_harvest(&c, &reply, &bus);
        assert!(reply.get("source_empty").is_none(), "{what}: {reply}");
        assert!(got_one(&changed, SOON), "{what}: no MenusChanged\n{}", bus.snake_out());
        assert!(!got_one(&changed, QUIET), "{what}: a second MenusChanged\n{}", bus.snake_out());
        assert_exported(&c, &focus(&c, &app), &bus);
        wait_until("the subscription ends", || app.subscriptions(0) == 0 && app.subscriptions(1) == 0);
        assert!(!got_one(&changed, QUIET), "{what}: MenusChanged after the export won\n{}", bus.snake_out());
    }
}

#[test]
fn a_dbusmenu_fill_before_the_layout_watch_refreshes_once() {
    let bus = Bus::new("ew-dm-race");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = DbusmenuApp::new(&bus.address, node(0, "", &[], vec![]));
    // Filled just after the read on focus, with no LayoutUpdated.
    app.fill_after_next_layout(node(0, "", &[], vec![node(3, "_Werkzeuge", &[], vec![node(30, "Frob", &[], vec![])])]));
    app.register(5);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    let reply = c.focus(&Window { app_id: APP, window_id: 5, ..Window::default() });
    harvest_file(&c, &reply, &bus);
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert!(got_one(&changed, SOON), "no MenusChanged\n{}", bus.snake_out());
    assert!(!got_one(&changed, QUIET), "a second MenusChanged\n{}", bus.snake_out());
    let reply = c.focus(&Window { app_id: APP, window_id: 5, ..Window::default() });
    assert_eq!(top_labels(&reply)[4], "Werkzeuge", "{}", bus.snake_out());
    // The watch is kept for the export now in use: no second re-read.
    assert!(!got_one(&changed, QUIET), "MenusChanged after the export won\n{}", bus.snake_out());
}

/// A dbusmenu export that stays empty is re-read once when its watch
/// starts, and raises nothing.
#[test]
fn an_empty_dbusmenu_that_stays_empty_raises_nothing() {
    let bus = Bus::new("ew-dm-still");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = DbusmenuApp::new(&bus.address, node(0, "", &[], vec![]));
    app.register(5);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    for _ in 0..2 {
        harvest_file(&c, &c.focus(&Window { app_id: APP, window_id: 5, ..Window::default() }), &bus);
    }
    assert!(!got_one(&changed, Duration::from_secs(1)), "{}", bus.snake_out());
    // Each focus reads it (priming, then the whole tree: two GetLayouts);
    // the watch, started once, read it once more.
    let reads = app.log.lock().unwrap().iter().filter(|l| l.starts_with("GetLayout")).count();
    assert_eq!(reads, 5, "{:?}", app.log.lock().unwrap());
}

/// Only an export that fell through is re-read when its watch starts: one
/// with items raises nothing on focus.
#[test]
fn a_dbusmenu_with_items_is_not_read_again() {
    let bus = Bus::new("ew-dm-full");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = DbusmenuApp::new(&bus.address, node(0, "", &[], vec![node(3, "_Werkzeuge", &[], vec![node(30, "Frob", &[], vec![])])]));
    app.register(5);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    let reply = c.focus(&Window { app_id: APP, window_id: 5, ..Window::default() });
    assert_eq!(top_labels(&reply)[4], "Werkzeuge", "{}", bus.snake_out());
    assert!(!got_one(&changed, Duration::from_secs(1)), "{}", bus.snake_out());
    let reads = app.log.lock().unwrap().iter().filter(|l| l.starts_with("GetLayout")).count();
    assert_eq!(reads, 2, "{:?}", app.log.lock().unwrap());
}
