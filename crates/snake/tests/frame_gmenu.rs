//! The frame end to end for a GMenuModel app, with a real snake and a fake
//! app on a private bus: FocusChanged gives the frame, OpenSubmenu("k:...")
//! builds each frame menu fresh from the app, ActivateItem routes by id
//! prefix, and action changes still raise MenusChanged.

mod bus_support;
mod fake_app;

use std::time::Duration;

use bus_support::*;
use fake_app::client::*;
use fake_app::*;

fn menus() -> Vec<Menu> {
    vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, vec![submenu("_Datei", 1, 0), submenu("_Edit", 2, 0), submenu("_Extras", 3, 0)]),
        // File's second section is in a group of its own, fetched in a
        // second round.
        (1, 0, vec![section(1, 1), section(4, 0)]),
        (1, 1, vec![with_accel(item("_Speichern", "app.save"), "<Primary>s"), item("Ö_ffnen", "win.open")]),
        (4, 0, vec![item("_Quit", "app.quit")]),
        (2, 0, vec![item("_Undo", "win.undo"), item("_Copy", "win.copy"), item("_Find", "win.find")]),
        (3, 0, vec![item("Frob", "app.frob"), item("Show _Grid", "win.show-grid"), submenu("More", 5, 0)]),
        (5, 0, vec![item("Deep", "app.deep")]),
    ]
}

const ACTIONS: &[(&str, bool, Option<bool>)] = &[
    ("app.save", true, None),
    ("app.quit", true, None),
    ("app.frob", true, None),
    ("app.deep", true, None),
    ("win.open", true, None),
    ("win.undo", true, None),
    ("win.copy", false, None),
    ("win.find", true, None),
    ("win.show-grid", true, Some(true)),
];

struct Setup {
    _snake: Snake,
    app: GMenuApp,
    client: Client,
    bus: Bus,
}

fn setup(tag: &str) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake();
    bus.wait_owned(SNAKE);
    let app = GMenuApp::new(&bus.address, menus(), ACTIONS);
    let client = Client { conn: bus.connect() };
    Setup { _snake: snake, app, client, bus }
}

fn focus(s: &Setup) -> serde_json::Value {
    let name = s.app.unique_name();
    s.client.focus(&Window {
        app_id: "org.example.Fake",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    })
}

#[test]
fn focus_gives_the_frame_with_the_apps_menus_placed_by_role() {
    let s = setup("gm-focus");
    let reply = focus(&s);
    assert_eq!(reply["app_name"], "Fake");
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(top_ids(&reply), ["k:app", "k:file", "k:edit", "k:view", "k:other:0", "k:window", "k:help"]);
    assert_eq!(top_labels(&reply), ["Fake", "File", "Edit", "View", "Extras", "Window", "Help"]);
    for item in reply["items"].as_array().unwrap() {
        assert_eq!(item["type"], "submenu");
        assert!(item.get("children").is_none());
    }
    // The submenus' groups were read for their roles, the section in a
    // group of its own in a second round.
    let log = s.app.log.lock().unwrap().clone();
    assert_eq!(log[..3], ["Start [0]", "Start [1, 2, 3]", "Start [4]"], "{log:?}");
}

#[test]
fn open_builds_each_frame_menu_fresh_with_live_state() {
    let s = setup("gm-open");
    focus(&s);

    let file = s.client.open("k:file");
    assert_eq!(labels(&file), ["Speichern", "Öffnen", "—", "Close Window"]);
    assert_eq!(entry(&file, "Speichern")["id"], "g:app.save");
    assert_eq!(entry(&file, "Speichern")["accel"], "<Primary>s");
    let close = entry(&file, "Close Window");
    assert_eq!(close["accel"], "<Primary>w");
    assert!(close.get("id").unwrap() == "" && close.get("action").is_none());

    let app = s.client.open("k:app");
    // The app's Quit merges into the builtin Quit (R3-3).
    assert_eq!(labels(&app), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(entry(&app, "Quit")["builtin"], "quit-app");
    assert!(!format!("{app:?}").contains("g:app.quit"));
    assert_eq!(entry(&app, "Hide Fake")["builtin"], "hide-app");

    let edit = s.client.open("k:edit");
    assert_eq!(labels(&edit), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find"]);
    assert_eq!(entry(&edit, "Undo")["id"], "g:win.undo");
    assert_eq!(entry(&edit, "Copy")["enabled"], false);
    assert_eq!(entry(&edit, "Redo")["accel"], "<Primary><Shift>z");

    // Enabled state is read when the menu opens, not cached from focus.
    s.app.set_enabled("win.copy", true);
    assert_eq!(entry(&s.client.open("k:edit"), "Copy")["enabled"], true);

    let extras = s.client.open("k:other:0");
    assert_eq!(labels(&extras), ["Frob", "Show Grid", "More"]);
    let grid = entry(&extras, "Show Grid");
    assert_eq!((grid["toggle_type"].as_str(), grid["toggle_state"].as_bool()), (Some("checkmark"), Some(true)));
    let more = entry(&extras, "More");
    assert_eq!((more["type"].as_str(), more["submenu_id"].as_str()), (Some("submenu"), Some("g:5")));

    // Nested submenus keep their own ids and are served as before.
    let deep = s.client.open("g:5");
    assert_eq!(labels(&deep), ["Deep"]);
    assert_eq!(deep[0]["id"], "g:app.deep");

    assert_eq!(labels(&s.client.open("k:view")), ["[fullscreen]"]);
    assert_eq!(labels(&s.client.open("k:window")), ["[window-management]"]);
    assert_eq!(labels(&s.client.open("k:help")), ["Help"], "Keyboard Shortcuts: no frame item (R2-2)");
    assert!(s.client.open("k:nope").is_empty());
}

#[test]
fn activate_routes_by_id_prefix_to_the_apps_actions() {
    let s = setup("gm-activate");
    focus(&s);
    // The extension opens a menu before it activates one of its items.
    for key in ["k:file", "k:edit", "k:other:0"] {
        s.client.open(key);
    }
    s.client.activate("g:app.save", "app.save");
    wait_log(&s.app.log, "Activate app.save");
    s.client.activate("g:win.undo", "win.undo");
    wait_log(&s.app.log, "Activate win.undo");

    // Ids no menu offered are refused and logged; snake keeps serving: an
    // action the app does not export, prefixes whose sources come later, a
    // dbusmenu id while the focused source is a GMenuModel, a frame menu,
    // garbage, an offered id carrying another action, and a bare action
    // name as ids were before K1 (K1-6: the extension upgrades with snake).
    for (id, action) in [
        ("x:app.about", "app.about"), ("a:page.save", "page.save"), ("n:/1/2", "/1/2"), ("d:3", "3"),
        ("k:file", ""), ("d:zz", ""), ("g:app.save", "app.quit"), ("app.frob", "app.frob"),
    ] {
        s.client.activate(id, action);
    }
    s.client.activate("g:app.frob", "app.frob");
    wait_log(&s.app.log, "Activate app.frob");
    let activations: Vec<_> = s.app.log.lock().unwrap().iter().filter(|l| l.starts_with("Activate")).cloned().collect();
    assert_eq!(activations, ["Activate app.save", "Activate win.undo", "Activate app.frob"]);
}

#[test]
fn action_changes_still_raise_menus_changed() {
    let s = setup("gm-changed");
    let changed = s.client.menus_changed();
    focus(&s);
    // The watch's AddMatch lands asynchronously; emit until snake reacts.
    for _ in 0..50 {
        s.app.emit_actions_changed(APP_PATH);
        if changed.recv_timeout(Duration::from_millis(100)).is_ok() {
            return;
        }
    }
    drop(s.bus);
    panic!("no MenusChanged after org.gtk.Actions.Changed");
}
