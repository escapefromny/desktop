//! Snake describes only the app's and the window's action groups, never
//! the menus object path (F3). A GTK app's menubar path
//! (`/org/gnome/<App>/menus/menubar`) serves org.gtk.Menus alone, so a
//! DescribeAll there only fails, on every menu open. So `unity.*` states
//! are unknown: the items stay enabled, as for any group that was not
//! read. A `unity.*` item is an appmenu-gtk-module menubar's, which
//! serves its actions on that path, so a click on one is an Activate
//! there (RB2-4), with the item's own target, never typed by DescribeAll.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::typed::*;
use fake_app::*;
use serde_json::Value as Json;

fn menus() -> Vec<Menu> {
    vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, vec![submenu("_View", 1, 0)]),
        (
            1,
            0,
            vec![
                item("Show _Grid", "win.show-grid"),
                item("_Frob", "app.frob"),
                item("_About", "app.about"),
                item("_Hide", "unity.hide"),
                item("_Vanish", "unity.vanish"),
                with_target(item("Pick _A", "unity.pick"), "a"),
                with_target(item("_Zoom 2", "unity.zoom"), 2i32),
                submenu("_More", 2, 0),
            ],
        ),
        // A nested submenu, served by OpenSubmenu("g:2").
        (2, 0, vec![item("Grid _Too", "win.show-grid"), item("Hide T_oo", "unity.hide")]),
    ]
}

fn exports() -> Vec<(&'static str, Action)> {
    vec![
        ("win.show-grid", action(true, "", Some(ov(true)))),
        ("app.frob", action(false, "", None)),
        ("app.about", action(true, "", None)),
        // Disabled, where the menubar path answers for `unity`: were it
        // read, Hide would show disabled and Vanish (not listed) too.
        ("unity.hide", action(false, "", None)),
        ("unity.pick", action(true, "s", Some(ov("a")))),
        ("unity.zoom", action(true, "i", Some(ov(1i32)))),
    ]
}

struct Setup {
    app: TypedGMenuApp,
    client: Client,
    bus: Bus,
    _snake: Snake,
}

fn setup(tag: &str, menubar_actions: bool) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake_logged(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = if menubar_actions {
        TypedGMenuApp::with_menubar_actions(&bus.address, menus(), exports())
    } else {
        TypedGMenuApp::new(&bus.address, menus(), exports())
    };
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
    Setup { app, client, bus, _snake: snake }
}

/// The frame menu (`k:...`) whose items include `label`.
fn menu_with(s: &Setup, label: &str) -> Vec<Json> {
    for key in ["k:app", "k:file", "k:edit", "k:view", "k:other:0", "k:other:1", "k:window", "k:help"] {
        let items = s.client.open(key);
        if items.iter().any(|i| i["label"] == label) {
            return items;
        }
    }
    panic!("no frame menu has {label}");
}

fn enabled(items: &[Json], labels: &[&str]) -> Vec<bool> {
    labels.iter().map(|l| entry(items, l)["enabled"].as_bool().unwrap()).collect()
}

/// Opens the View menu and its nested More submenu.
fn open_view(s: &Setup) -> (Vec<Json>, Vec<Json>) {
    let view = menu_with(s, "Hide");
    let more = entry(&view, "More")["submenu_id"].as_str().unwrap().to_string();
    (view.clone(), s.client.open(&more))
}

#[test]
fn opening_menus_describes_the_app_and_window_groups_only() {
    let s = setup("mp-describe", true);
    let (view, more) = open_view(&s);
    let described = s.app.logged("DescribeAll");
    assert!(described.iter().any(|l| l == "DescribeAll app"), "{described:?}");
    assert!(described.iter().any(|l| l == "DescribeAll win"), "{described:?}");
    assert!(!described.iter().any(|l| l == "DescribeAll unity"), "the menus path was described: {described:?}");
    // The app's and the window's states are still read, in the frame's
    // menu and in a nested submenu.
    assert_eq!(entry(&view, "Show Grid")["toggle_type"], "checkmark");
    assert_eq!(entry(&view, "Show Grid")["toggle_state"], true);
    assert_eq!(enabled(&view, &["Show Grid", "Frob"]), [true, false]);
    assert_eq!(entry(&more, "Grid Too")["toggle_state"], true);
    // unity.* is unknown, not "not exported": enabled, without a toggle.
    assert_eq!(enabled(&view, &["Hide", "Vanish", "Pick A"]), [true, true, true]);
    let pick = entry(&view, "Pick A");
    assert_eq!((pick["toggle_type"].as_str(), pick["toggle_state"].as_bool()), (None, None), "{pick}");
    assert_eq!(enabled(&more, &["Hide Too"]), [true]);
}

#[test]
fn a_gtk_menubar_without_actions_is_never_described() {
    // As GTK exports it: org.gtk.Menus alone on the menubar path. The live
    // symptom was "DescribeAll on <menubar> failed: UnknownMethod" on
    // every open.
    let s = setup("mp-gtk", false);
    let (view, more) = open_view(&s);
    open_view(&s);
    assert_eq!(enabled(&view, &["Show Grid", "Frob", "Hide", "Vanish"]), [true, false, true, true]);
    assert_eq!(enabled(&more, &["Grid Too", "Hide Too"]), [true, true]);
    let out = s.bus.snake_out();
    assert!(!out.contains(&format!("DescribeAll on {MENUBAR}")), "snake described the menus path:\n{out}");
    assert!(!out.contains("No such interface"), "snake called an interface the app does not serve:\n{out}");
    assert!(!s.app.logged("DescribeAll app").is_empty() && !s.app.logged("DescribeAll win").is_empty());
}

#[test]
fn unity_items_are_activated_on_the_menubar_path_never_described() {
    let s = setup("mp-activate", true);
    open_view(&s);
    s.client.activate("g:unity.hide", "unity.hide");
    wait_log(&s.app.log, "Activate unity.hide [] []");
    // A target is passed as the item gave it, a string or an int32.
    s.client.activate("g:unity.pick::a", "unity.pick");
    wait_log(&s.app.log, r#"Activate unity.pick ["s:\"a\""] []"#);
    s.client.activate("g:unity.zoom(int32 2)", "unity.zoom");
    wait_log(&s.app.log, r#"Activate unity.zoom ["i:2"] []"#);
    s.client.activate("g:win.show-grid", "win.show-grid");
    wait_log(&s.app.log, "Activate win.show-grid [] []");
    assert_eq!(
        s.app.logged("Activate"),
        [
            "Activate unity.hide [] []",
            r#"Activate unity.pick ["s:\"a\""] []"#,
            r#"Activate unity.zoom ["i:2"] []"#,
            "Activate win.show-grid [] []"
        ]
    );
    // Never described, not even to type a target.
    assert!(s.app.logged("DescribeAll unity").is_empty(), "{:?}", s.app.logged("DescribeAll"));
    // App actions still run too.
    s.client.activate("g:app.about", "app.about");
    wait_log(&s.app.log, "Activate app.about [] []");
}

/// An org.gtk.Actions on the menubar path that refuses every Activate
/// with an error text holding a newline and a forged log line.
struct Refusing;

#[zbus::interface(name = "org.gtk.Actions")]
impl Refusing {
    fn activate(
        &self,
        _name: String,
        _parameter: Vec<zbus::zvariant::OwnedValue>,
        _platform: std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
    ) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::Failed("no\n  [activate] forged".into()))
    }
}

/// RB2-9: what the app answers is its text; snake's log escapes it, so it
/// never makes a log line of its own.
#[test]
fn the_apps_error_text_is_escaped_in_the_log() {
    let mut s = setup("mp-escape", false);
    assert!(s.app.conn.object_server().at(MENUBAR, Refusing).unwrap());
    open_view(&s);
    // ActivateItem answers once the activation is done.
    s.client.activate("g:unity.hide", "unity.hide");
    s.client.activate("g:win.show-grid", "win.show-grid");
    wait_log(&s.app.log, "Activate win.show-grid [] []");
    let err = s._snake.stderr();
    assert!(err.contains(r#"[gmenu] Activate("unity.hide") failed: "#), "{err}");
    assert!(err.contains(r"no\n  [activate] forged"), "{err}");
    assert!(!err.lines().any(|l| l.starts_with("  [activate] forged")), "{err}");
}
