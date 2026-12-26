//! K1-2 end to end: an exported menu whose top level holds items rather
//! than menus (an old-style GTK app menu, a dbusmenu root with leaves) is
//! content, not an empty source, and its About, Preferences and Quit land
//! in AppName, run by the app's own actions.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::client::*;
use fake_app::*;

const BARE: [&str; 6] = ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"];

#[test]
fn an_old_style_gmenu_app_menu_fills_appname_and_is_not_empty() {
    let bus = Bus::new("gm-appmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let menus = vec![(
        0,
        0,
        vec![item("About Fake", "app.about"), item("_Preferences", "app.preferences"), item("_Quit", "app.quit")],
    )];
    let actions = [("app.about", true, None), ("app.preferences", true, None), ("app.quit", true, None)];
    let app = GMenuApp::new(&bus.address, menus, &actions);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();

    let reply = client.focus(&Window {
        app_id: "org.example.Fake",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(top_ids(&reply), BARE);

    let app_menu = client.open("k:app");
    assert_eq!(
        labels(&app_menu),
        ["About Fake", "Preferences", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
    assert_eq!(entry(&app_menu, "About Fake")["id"], "g:app.about");
    assert_eq!(entry(&app_menu, "Preferences")["id"], "g:app.preferences");
    // The app's Quit merges into the builtin Quit (R3-3).
    assert_eq!(entry(&app_menu, "Quit")["builtin"], "quit-app");
    assert!(!format!("{app_menu:?}").contains("g:app.quit"));

    client.activate("g:app.preferences", "app.preferences");
    wait_log(&app.log, "Activate app.preferences");
}

#[test]
fn a_dbusmenu_root_with_leaves_fills_appname_and_is_not_empty() {
    let bus = Bus::new("dm-appmenu");
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let root = node(0, "", &[], vec![
        node(1, "About Fake", &[], vec![]),
        node(2, "New _Window", &["Control", "n"], vec![]),
        node(3, "_Quit", &["Control", "q"], vec![]),
    ]);
    let app = DbusmenuApp::new(&bus.address, root);
    app.register(91);
    let client = Client { conn: bus.connect() };

    let reply = client.focus(&Window { app_id: "org.example.Dbus", window_id: 91, ..Window::default() });
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(top_ids(&reply), BARE);

    let app_menu = client.open("k:app");
    assert_eq!(
        labels(&app_menu),
        ["About Fake", "—", "New Window", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
    // The app's Quit merges into the builtin Quit (R3-3).
    assert_eq!(entry(&app_menu, "Quit")["builtin"], "quit-app");
    assert!(!format!("{app_menu:?}").contains("d:3"));
    client.activate("d:2", "2");
    wait_log(&app.log, "Event 2 clicked");
}
