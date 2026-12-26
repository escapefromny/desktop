//! S1-1, S1-3: ActivateItem runs only the ids snake offered for the current
//! focus, with a real snake and fake apps on a private bus. A forged id is
//! refused even when the app exports the action; an id offered for an
//! earlier focus is refused, even by an app that exports the same action;
//! ids from nested g: and d: submenus are offered once the submenu opens.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::*;

fn exports() -> Vec<(&'static str, Action)> {
    vec![
        ("app.about", action(true, "", None)),
        ("app.quit", action(true, "", None)),
        ("app.kill", action(true, "", None)),
        ("app.power-off", action(true, "", None)),
        ("win.format-disk", action(true, "", None)),
        ("win.treeview-trash", action(true, "", None)),
        ("win.mode", action(true, "s", Some(ov("dark")))),
    ]
}

fn focus_actions(client: &Client, app: &ActionsApp, app_id: &str, window_id: u32) {
    let name = app.unique_name();
    client.focus(&Window {
        app_id,
        window_id,
        bus_name: &name,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
}

fn activations(log: &Log) -> Vec<String> {
    log.lock().unwrap().iter().filter(|l| l.starts_with("Activate")).cloned().collect()
}

#[test]
fn a_forged_x_id_is_refused_even_when_the_app_exports_the_action() {
    let bus = Bus::new("off-forged");
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = ActionsApp::new(&bus.address, exports());
    let client = Client { conn: bus.connect() };
    focus_actions(&client, &app, "org.example.Actions", 1);
    for key in ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"] {
        client.open(key);
    }
    let described = app.logged("DescribeAll").len();

    for (id, action) in [
        ("x:app.kill", "app.kill"), ("x:app.power-off", "app.power-off"), ("x:win.format-disk", "win.format-disk"),
        ("x:win.treeview-trash", "win.treeview-trash"), ("x:win.mode::light", "win.mode"),
        // An offered id with another action, and an offered action under
        // another prefix.
        ("x:app.about", "app.kill"), ("g:app.about", "app.about"),
    ] {
        client.activate(id, action);
    }
    // Refused before anything reached the app: not even a DescribeAll.
    assert!(activations(&app.log).is_empty(), "{:?}", app.log.lock().unwrap());
    assert_eq!(app.logged("DescribeAll").len(), described);

    client.activate("x:app.about", "app.about");
    wait_log(&app.log, "Activate app.about [] []");
    assert_eq!(activations(&app.log), ["Activate app.about [] []"]);
}

#[test]
fn an_id_offered_for_an_earlier_focus_is_refused() {
    let bus = Bus::new("off-stale");
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let a = ActionsApp::new(&bus.address, exports());
    let b = ActionsApp::new(&bus.address, exports());
    let client = Client { conn: bus.connect() };

    focus_actions(&client, &a, "org.example.A", 1);
    assert_eq!(entry(&client.open("k:app"), "About")["id"], "x:app.about");
    // Focus moves to B, which exports app.about too: A's About, clicked
    // late, runs on neither.
    focus_actions(&client, &b, "org.example.B", 2);
    client.activate("x:app.about", "app.about");
    // Back on A: a new focus, so A's old menu is stale as well.
    focus_actions(&client, &a, "org.example.A", 1);
    client.activate("x:app.about", "app.about");
    assert!(activations(&a.log).is_empty(), "{:?}", a.log.lock().unwrap());
    assert!(activations(&b.log).is_empty(), "{:?}", b.log.lock().unwrap());

    // Once A's menu is opened for this focus, its About runs, on A only.
    // Its app.quit is never offered: Quit is the shell's builtin (R3-3).
    client.open("k:app");
    client.activate("x:app.quit", "app.quit");
    client.activate("x:app.about", "app.about");
    wait_log(&a.log, "Activate app.about [] []");
    assert_eq!(activations(&a.log), ["Activate app.about [] []"]);
    assert!(activations(&b.log).is_empty(), "{:?}", b.log.lock().unwrap());
}

#[test]
fn items_of_nested_gmenu_submenus_are_offered_once_opened() {
    let bus = Bus::new("off-gmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let menus = vec![
        (0, 0, vec![submenu("_Tools", 1, 0)]),
        (1, 0, vec![item("Frob", "app.frob"), submenu("More", 2, 0)]),
        (2, 0, vec![item("Deep", "app.deep"), submenu("Deeper", 3, 0)]),
        (3, 0, vec![item("Deepest", "app.deepest")]),
    ];
    let actions = [("app.frob", true, None), ("app.deep", true, None), ("app.deepest", true, None)];
    let app = GMenuApp::new(&bus.address, menus, &actions);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    client.focus(&Window {
        app_id: "org.example.Fake",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });

    // Nothing is offered before its menu opens.
    client.activate("g:app.frob", "app.frob");
    let tools = client.open("k:other:0");
    assert_eq!(labels(&tools), ["Frob", "More"]);
    let more = entry(&tools, "More")["submenu_id"].as_str().unwrap().to_string();
    client.activate("g:app.deep", "app.deep");
    let more_items = client.open(&more);
    assert_eq!(labels(&more_items), ["Deep", "Deeper"]);
    let deeper = entry(&more_items, "Deeper")["submenu_id"].as_str().unwrap().to_string();
    client.activate("g:app.deepest", "app.deepest");
    assert!(activations(&app.log).is_empty(), "{:?}", app.log.lock().unwrap());

    assert_eq!(labels(&client.open(&deeper)), ["Deepest"]);
    for action in ["app.frob", "app.deep", "app.deepest"] {
        client.activate(&format!("g:{action}"), action);
        wait_log(&app.log, &format!("Activate {action}"));
    }
    assert_eq!(activations(&app.log), ["Activate app.frob", "Activate app.deep", "Activate app.deepest"]);
}

#[test]
fn items_of_nested_dbusmenu_submenus_are_offered_once_shown() {
    let bus = Bus::new("off-dbusmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let tree = node(0, "", &[], vec![node(3, "_Tools", &[], vec![
        node(30, "Frob", &[], vec![]),
        node(31, "More", &[], vec![node(310, "Deep", &[], vec![])]),
    ])]);
    let app = DbusmenuApp::new(&bus.address, tree);
    app.register(7);
    let client = Client { conn: bus.connect() };
    client.focus(&Window { app_id: "org.example.Dbus", window_id: 7, ..Window::default() });

    client.activate("d:30", "30");
    client.activate("d:310", "310");
    assert!(!app.log.lock().unwrap().iter().any(|l| l.ends_with("clicked")), "{:?}", app.log.lock().unwrap());

    let tools = client.open("k:other:0");
    assert_eq!(labels(&tools), ["Frob", "More"]);
    assert_eq!(labels(&client.open("d:31")), ["Deep"]);
    client.activate("d:30", "30");
    wait_log(&app.log, "Event 30 clicked");
    client.activate("d:310", "310");
    wait_log(&app.log, "Event 310 clicked");
    // A dbusmenu submenu is opened, never clicked.
    client.activate("d:31", "31");
    let clicked: Vec<_> = app.log.lock().unwrap().iter().filter(|l| l.ends_with("clicked")).cloned().collect();
    assert_eq!(clicked, ["Event 30 clicked", "Event 310 clicked"]);
}
