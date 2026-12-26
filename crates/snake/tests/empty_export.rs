//! An exported menubar with nothing in it is no export (gtk4-inject-r3
//! G2), end to end with a real snake and fake apps on a private bus: the
//! gtk4-menus module may export an empty menubar (Yelp), and the module
//! must never leave an app worse off than its harvest. So resolution goes
//! on to the next step, as if the app exported nothing, and the export is
//! still watched: once it fills, MenusChanged has the extension ask again,
//! and the export wins. A GMenu app tells only a client that holds a
//! subscription (Start without End) that its menus changed, so snake holds
//! one while the focus fell through, and ends it when the watch is
//! replaced.

mod bus_support;
mod empty_export_support;
mod fake_app;
mod harvest_support;

use std::time::Duration;

use bus_support::*;
use empty_export_support::*;
use fake_app::client::*;
use fake_app::*;

#[test]
fn an_empty_gmenu_export_falls_through_to_the_harvest() {
    let bus = Bus::new("ee-gm");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = app(&bus, vec![(0, 0, vec![])]);
    let c = Client { conn: bus.connect() };
    let reply = focus(&c, &app);
    assert_harvest(&c, &reply, &bus);
    // As if the app exported nothing: no retries asked of the extension
    // (RB3-1); the fill watch tells it when the export fills.
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(logged(&bus, "[resolve] step: harvest"), 1, "{}", bus.snake_out());
    // Logged once per focus.
    assert_eq!(logged(&bus, FELL_THROUGH), 1, "{}", bus.snake_out());
    focus(&c, &app);
    assert_eq!(logged(&bus, FELL_THROUGH), 2, "{}", bus.snake_out());
    // The app's own menu items are not offered: the source is not used.
    c.activate("g:app.frob", "app.frob");
    std::thread::sleep(Duration::from_millis(200));
    assert!(!app.log.lock().unwrap().iter().any(|l| l.starts_with("Activate")), "{:?}", app.log.lock().unwrap());
}

#[test]
fn an_export_of_only_empty_menus_and_sections_is_empty() {
    let bus = Bus::new("ee-hollow");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let hollow = vec![
        (0, 0, vec![submenu("_File", 1, 0), section(0, 1)]),
        (0, 1, vec![submenu("_Edit", 2, 0)]),
        (1, 0, vec![]),
        (2, 0, vec![section(2, 1)]),
        (2, 1, vec![]),
    ];
    let app = app(&bus, hollow);
    let c = Client { conn: bus.connect() };
    let reply = focus(&c, &app);
    assert_harvest(&c, &reply, &bus);
    assert_eq!(logged(&bus, FELL_THROUGH), 1, "{}", bus.snake_out());
}

#[test]
fn an_item_at_any_depth_makes_the_export_win() {
    let bus = Bus::new("ee-deep");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let c = Client { conn: bus.connect() };
    let shapes: Vec<(&str, Vec<Menu>)> = vec![
        ("a submenu with an item", gadgets()),
        ("only sections at the top", vec![(0, 0, vec![section(0, 1)]), (0, 1, vec![submenu("_Gadgets", 1, 0)]), (1, 0, vec![item("Frob", "app.frob")])]),
        ("an item in a section of the submenu", vec![(0, 0, vec![submenu("_Gadgets", 1, 0)]), (1, 0, vec![section(1, 1)]), (1, 1, vec![item("Frob", "app.frob")])]),
        ("only a nested submenu", vec![(0, 0, vec![submenu("_Gadgets", 1, 0)]), (1, 0, vec![submenu("Deeper", 2, 0)]), (2, 0, vec![item("Frob", "app.frob")])]),
    ];
    for (n, (what, menus)) in shapes.into_iter().enumerate() {
        let app = app(&bus, menus);
        let reply = focus(&c, &app);
        assert_eq!(top_labels(&reply), EXPORTED, "{what}\n{}", bus.snake_out());
        assert!(reply.get("source_empty").is_none(), "{what}: {reply}");
        assert_eq!(logged(&bus, "[resolve] step: exported"), n + 1, "{what}");
    }
    // A loose top-level item is content too: it goes to AppName.
    let app = app(&bus, vec![(0, 0, vec![item("Frob", "app.frob")])]);
    let reply = focus(&c, &app);
    assert_eq!(top_labels(&reply), HARVESTED);
    assert!(labels(&c.open("k:app")).contains(&"Frob".to_string()));
    assert_eq!(logged(&bus, "[resolve] step: exported"), 5);
    assert_eq!(logged(&bus, FELL_THROUGH), 0, "{}", bus.snake_out());
}

#[test]
fn an_empty_gmenu_export_that_fills_wins_on_the_next_refresh() {
    let bus = Bus::new("ee-fill");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = app(&bus, vec![(0, 0, vec![])]);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    assert_harvest(&c, &focus(&c, &app), &bus);
    // Snake holds one subscription to the menubar while it falls through.
    wait_until("snake subscribes", || app.subscriptions(0) == 1);
    // A second focus of the same export keeps that one.
    assert_harvest(&c, &focus(&c, &app), &bus);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(app.subscriptions(0), 1, "{:?}", app.log.lock().unwrap());
    drain(&changed);

    // The module fills the menubar: the app tells its subscriber.
    assert!(app.set_menus(gadgets()), "nobody subscribed: {:?}", app.log.lock().unwrap());
    assert!(got_one(&changed, Duration::from_secs(5)), "no MenusChanged\n{}", bus.snake_out());
    // The extension's refetch: the export wins now.
    assert_exported(&c, &focus(&c, &app), &bus);
    // The held subscription is ended once the export is read as usual.
    wait_until("the subscription ends", || app.subscriptions(0) == 0);
}

#[test]
fn the_held_subscription_ends_when_focus_moves_on() {
    let bus = Bus::new("ee-moved");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = app(&bus, vec![(0, 0, vec![])]);
    let other = app_other(&bus);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    focus(&c, &app);
    wait_until("snake subscribes", || app.subscriptions(0) == 1);
    // Another app, with an export of its own, takes the focus.
    let name = other.unique_name();
    let reply = c.focus(&Window { app_id: "org.example.Other", bus_name: &name, menubar_path: MENUBAR, ..Window::default() });
    assert_eq!(top_labels(&reply)[4], "Gadgets");
    wait_until("the subscription ends", || app.subscriptions(0) == 0);
    assert_eq!(calls(&app, "Start"), calls(&app, "End"), "{:?}", app.log.lock().unwrap());
    // The first app filling now raises nothing.
    drain(&changed);
    assert!(!app.set_menus(gadgets()));
    assert!(!got_one(&changed, Duration::from_millis(500)), "{}", bus.snake_out());

    // A focus with no export at all ends it too.
    let empty = app_empty(&bus);
    focus(&c, &empty);
    wait_until("snake subscribes", || empty.subscriptions(0) == 1);
    c.focus(&Window { app_id: "org.example.Nothing", ..Window::default() });
    wait_until("the subscription ends", || empty.subscriptions(0) == 0);
}

fn app_other(bus: &Bus) -> GMenuApp {
    app(bus, gadgets())
}

fn app_empty(bus: &Bus) -> GMenuApp {
    app(bus, vec![(0, 0, vec![])])
}

#[test]
fn an_empty_dbusmenu_falls_through_and_its_layout_update_refreshes() {
    let bus = Bus::new("ee-dm");
    let root = tempfile::tempdir().unwrap();
    let _snake = snake_in(&bus, root.path());
    let app = DbusmenuApp::new(&bus.address, node(0, "", &[], vec![]));
    app.register(5);
    let c = Client { conn: bus.connect() };
    let changed = c.menus_changed();
    let reply = c.focus(&Window { app_id: APP, window_id: 5, ..Window::default() });
    // No exported action groups here: the harvest's items run by keystroke.
    harvest_file(&c, &reply, &bus);
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(logged(&bus, FELL_THROUGH), 1, "{}", bus.snake_out());
    drain(&changed);

    app.set_root(node(0, "", &[], vec![node(3, "_Werkzeuge", &[], vec![node(30, "Frob", &[], vec![])])]));
    let mut seen = false;
    for _ in 0..50 {
        app.emit_layout_updated();
        if got_one(&changed, Duration::from_millis(100)) {
            seen = true;
            break;
        }
    }
    assert!(seen, "no MenusChanged after LayoutUpdated\n{}", bus.snake_out());
    let reply = c.focus(&Window { app_id: APP, window_id: 5, ..Window::default() });
    assert_eq!(top_labels(&reply)[4], "Werkzeuge", "{}", bus.snake_out());
    assert_eq!(labels(&c.open("k:other:0")), ["Frob"]);
}
