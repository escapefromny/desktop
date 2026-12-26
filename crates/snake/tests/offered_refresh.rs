//! S1-15: a FocusChanged for the same window and the same menu source is a
//! refresh, not a focus change: what snake offered before it, nested
//! submenus included, still runs. A different window, or the same window
//! with another source (an app restarted under the same window id), still
//! clears, with a real snake and fake apps on a private bus. A menu read
//! that straddles a refresh still offers its items (S1-16), and a
//! superseded FocusChanged leaves the winner's offers alone (S1-17).

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::*;
use std::time::Duration;

fn clicks(app: &DbusmenuApp) -> Vec<String> {
    app.log.lock().unwrap().iter().filter(|l| l.ends_with("clicked")).cloned().collect()
}

fn activations(log: &Log) -> Vec<String> {
    log.lock().unwrap().iter().filter(|l| l.starts_with("Activate")).cloned().collect()
}

fn tools_tree() -> Node {
    node(0, "", &[], vec![node(3, "_Tools", &[], vec![
        node(30, "Frob", &[], vec![]),
        node(31, "More", &[], vec![node(310, "Deep", &[], vec![])]),
    ])])
}

fn tools_menus() -> Vec<Menu> {
    vec![
        (0, 0, vec![submenu("_Tools", 1, 0)]),
        (1, 0, vec![item("Frob", "app.frob"), submenu("More", 2, 0)]),
        (2, 0, vec![item("Deep", "app.deep")]),
    ]
}

const TOOLS_ACTIONS: [(&str, bool, Option<bool>); 2] = [("app.frob", true, None), ("app.deep", true, None)];

fn gmenu_window<'a>(name: &'a str, window_id: u32) -> Window<'a> {
    Window {
        app_id: "org.example.Fake",
        window_id,
        bus_name: name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
    }
}

/// Opens Tools and its nested More, as the user does.
fn open_tools(client: &Client) {
    let tools = client.open("k:other:0");
    assert_eq!(labels(&tools), ["Frob", "More"]);
    let more = entry(&tools, "More")["submenu_id"].as_str().unwrap().to_string();
    assert_eq!(labels(&client.open(&more)), ["Deep"]);
}

#[test]
fn a_refresh_of_the_same_gmenu_window_keeps_what_was_offered() {
    let bus = Bus::new("ref-gmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = GMenuApp::new(&bus.address, tools_menus(), &TOOLS_ACTIONS);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    let first = client.focus(&gmenu_window(&name, 5));
    open_tools(&client);

    // The refresh (MenusChanged → FocusChanged), with the menu left open.
    let again = client.focus(&gmenu_window(&name, 5));
    assert_eq!(first, again, "the extension keeps the menu open only for the same reply");
    for action in ["app.frob", "app.deep"] {
        client.activate(&format!("g:{action}"), action);
        wait_log(&app.log, &format!("Activate {action}"));
    }
    assert_eq!(activations(&app.log), ["Activate app.frob", "Activate app.deep"]);
}

#[test]
fn a_refresh_of_the_same_dbusmenu_window_keeps_its_opened_submenus() {
    // The S1-r6 probe: the menu and a nested d: submenu are open when the
    // refresh comes.
    let bus = Bus::new("ref-dbusmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = DbusmenuApp::new(&bus.address, tools_tree());
    app.register(7);
    let client = Client { conn: bus.connect() };
    let window = Window { app_id: "org.example.Dbus", window_id: 7, ..Window::default() };
    let first = client.focus(&window);
    assert_eq!(labels(&client.open("k:other:0")), ["Frob", "More"]);
    assert_eq!(labels(&client.open("d:31")), ["Deep"]);

    assert_eq!(client.focus(&window), first);
    client.activate("d:30", "30");
    wait_log(&app.log, "Event 30 clicked");
    client.activate("d:310", "310");
    wait_log(&app.log, "Event 310 clicked");
    // Still only what was offered: a submenu is opened, never clicked.
    client.activate("d:31", "31");
    client.activate("d:3", "3");
    assert_eq!(clicks(&app), ["Event 30 clicked", "Event 310 clicked"]);
}

#[test]
fn an_app_restarted_under_the_same_dbusmenu_window_is_a_new_focus() {
    let bus = Bus::new("ref-dbus-new");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let old = DbusmenuApp::new(&bus.address, tools_tree());
    old.register(7);
    let client = Client { conn: bus.connect() };
    let window = Window { app_id: "org.example.Dbus", window_id: 7, ..Window::default() };
    client.focus(&window);
    client.open("k:other:0");
    client.open("d:31");

    // A new process registers the same window: another sender.
    let new = DbusmenuApp::new(&bus.address, tools_tree());
    new.register(7);
    client.focus(&window);
    client.activate("d:30", "30");
    client.activate("d:310", "310");

    // Once its own menu is opened, the new app's items run: so the two
    // refused above were refused, not lost.
    client.open("k:other:0");
    client.activate("d:30", "30");
    wait_log(&new.log, "Event 30 clicked");
    assert_eq!(clicks(&new), ["Event 30 clicked"]);
    assert!(clicks(&old).is_empty(), "{:?}", old.log.lock().unwrap());
}

#[test]
fn another_gmenu_app_on_the_same_window_id_is_a_new_focus() {
    let bus = Bus::new("ref-gmenu-new");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let a = GMenuApp::new(&bus.address, tools_menus(), &TOOLS_ACTIONS);
    let b = GMenuApp::new(&bus.address, tools_menus(), &TOOLS_ACTIONS);
    let client = Client { conn: bus.connect() };
    let (a_name, b_name) = (a.unique_name(), b.unique_name());
    client.focus(&gmenu_window(&a_name, 5));
    open_tools(&client);

    client.focus(&gmenu_window(&b_name, 5));
    client.activate("g:app.frob", "app.frob");
    client.activate("g:app.deep", "app.deep");
    client.open("k:other:0");
    client.activate("g:app.frob", "app.frob");
    wait_log(&b.log, "Activate app.frob");
    assert_eq!(activations(&b.log), ["Activate app.frob"]);
    assert!(activations(&a.log).is_empty(), "{:?}", a.log.lock().unwrap());
}

#[test]
fn another_window_of_the_same_app_is_a_new_focus() {
    // The same bus name and paths, as an app's windows can share: only the
    // window id differs.
    let bus = Bus::new("ref-window");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = GMenuApp::new(&bus.address, tools_menus(), &TOOLS_ACTIONS);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    client.focus(&gmenu_window(&name, 5));
    open_tools(&client);

    client.focus(&gmenu_window(&name, 6));
    client.activate("g:app.frob", "app.frob");
    client.activate("g:app.deep", "app.deep");
    client.open("k:other:0");
    client.activate("g:app.frob", "app.frob");
    wait_log(&app.log, "Activate app.frob");
    assert_eq!(activations(&app.log), ["Activate app.frob"]);
}

#[test]
fn exported_actions_carry_over_only_for_the_same_action_groups() {
    // No exported menu: the standard app menu's x: items, routed through
    // the window's action groups, which are part of its source.
    let bus = Bus::new("ref-actions");
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let exports = || vec![("app.about", action(true, "", None)), ("app.quit", action(true, "", None))];
    let a = ActionsApp::new(&bus.address, exports());
    let b = ActionsApp::new(&bus.address, exports());
    let client = Client { conn: bus.connect() };
    let (a_name, b_name) = (a.unique_name(), b.unique_name());
    let window = |name| Window {
        app_id: "org.example.A",
        window_id: 3,
        bus_name: name,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    };
    client.focus(&window(&a_name));
    assert_eq!(entry(&client.open("k:app"), "About")["id"], "x:app.about");
    client.focus(&window(&a_name));
    client.activate("x:app.about", "app.about");
    wait_log(&a.log, "Activate app.about [] []");

    // The same window id, now B's action groups: A's About runs nowhere.
    client.focus(&window(&b_name));
    client.activate("x:app.about", "app.about");
    client.open("k:app");
    client.activate("x:app.about", "app.about");
    wait_log(&b.log, "Activate app.about [] []");
    assert_eq!(activations(&b.log), ["Activate app.about [] []"]);
    assert_eq!(activations(&a.log), ["Activate app.about [] []"]);
}

#[test]
fn a_menu_read_during_a_refresh_still_runs() {
    // S1-16: Tools is read under the old generation while the refresh
    // installs; its items were read from this window and source.
    let bus = Bus::new("ref-straddle");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = DbusmenuApp::new(&bus.address, tools_tree());
    app.register(7);
    let client = Client { conn: bus.connect() };
    let window = Window { app_id: "org.example.Dbus", window_id: 7, ..Window::default() };
    let first = client.focus(&window);
    app.set_block(Method::GetLayout, Some(0), 200);
    let opener = {
        let conn = bus.connect();
        std::thread::spawn(move || labels(&Client { conn }.open("k:other:0")))
    };
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(client.focus(&window), first);
    assert_eq!(opener.join().unwrap(), ["Frob", "More"]);
    app.set_block(Method::GetLayout, None, 0);
    client.activate("d:30", "30");
    wait_log(&app.log, "Event 30 clicked");
    assert_eq!(clicks(&app), ["Event 30 clicked"]);
}

#[test]
fn a_superseded_focus_leaves_the_winners_offers_alone() {
    // S1-17: a FocusChanged that loses the race (S1-8) must not touch the
    // offered set of the focus that won.
    let bus = Bus::new("ref-super");
    let _snake = bus.snake_with(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let dbus = DbusmenuApp::new(&bus.address, tools_tree());
    dbus.register(7);
    // Step 5 on window 8: DescribeAll answers late, so its FocusChanged
    // installs after window 7's and is superseded.
    let slow = ActionsApp::new(&bus.address, vec![("app.about", action(true, "", None))]);
    slow.set_delay(200);
    let slow_name = slow.unique_name();
    let earlier = {
        let conn = bus.connect();
        std::thread::spawn(move || {
            Client { conn }.focus(&Window {
                app_id: "org.example.Slow",
                window_id: 8,
                bus_name: &slow_name,
                app_actions_path: APP_PATH,
                win_actions_path: WIN_PATH,
                ..Window::default()
            });
        })
    };
    std::thread::sleep(Duration::from_millis(40));
    let client = Client { conn: bus.connect() };
    client.focus(&Window { app_id: "org.example.Dbus", window_id: 7, ..Window::default() });
    assert_eq!(labels(&client.open("k:other:0")), ["Frob", "More"]);
    earlier.join().unwrap();
    client.activate("d:30", "30");
    wait_log(&dbus.log, "Event 30 clicked");
    assert_eq!(clicks(&dbus), ["Event 30 clicked"]);
}
