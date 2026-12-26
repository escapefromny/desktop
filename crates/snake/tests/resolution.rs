//! Menu resolution end to end (M1b), with a real snake and fake apps on a
//! private bus: the first step that applies wins. A curated menu (the
//! user's, then the shipped one) wins over an exported menu; an exported
//! menu wins over the app's harvest; the harvest, placed with the layout
//! table, wins over the standard menu; the standard menu is the rest.
//! AT-SPI is not running on this bus, so steps 3 and 4 never read the
//! window: step 4 here is the harvest alone (the headless tests cover the
//! live AT-SPI parts).

mod bus_support;
mod fake_app;
mod harvest_support;

use std::path::Path;

use bus_support::*;
use fake_app::actions::*;
use fake_app::client::*;
use fake_app::*;
use serde_json::Value as Json;

const APP: &str = "com.example.App";

/// The apps' files: the fixture app's desktop file and binary, a shipped
/// menus directory, and the cache, all under `root`.
fn snake_in(bus: &Bus, root: &Path) -> Snake {
    let s = |p: &str| root.join(p).display().to_string();
    let snake = bus.snake_with(&[
        ("XDG_DATA_DIRS", &s("share")),
        ("XDG_CACHE_HOME", &s("cache")),
        ("PATH", &s("bin")),
        ("SNAKE_SHIPPED_MENUS_DIR", &s("shipped")),
    ]);
    bus.wait_owned(SNAKE);
    snake
}

fn curated(dir: &Path, file: &str, label: &str, action: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let body = format!(
        r#"{{"format": 2, "menus": [{{"role": "none", "label": "Tools", "items": [
            {{"label": "{label}", "accel": "<Primary>j", "sources": [{{"action": "{action}"}}]}}
        ]}}]}}"#
    );
    std::fs::write(dir.join(file), body).unwrap();
}

fn gmenu_app(bus: &Bus) -> GMenuApp {
    let menus = vec![
        (0, 0, vec![submenu("_Gadgets", 1, 0)]),
        (1, 0, vec![item("Frob", "app.frob")]),
    ];
    GMenuApp::new(&bus.address, menus, &[("app.frob", true, None), ("app.tool", true, None)])
}

fn focus_gmenu(c: &Client, app: &GMenuApp, app_id: &str) -> Json {
    let name = app.unique_name();
    c.focus(&Window {
        app_id,
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    })
}

#[test]
fn a_users_curated_menu_wins_over_the_shipped_one_and_an_exported_menu() {
    let bus = Bus::new("res-cur");
    let root = tempfile::tempdir().unwrap();
    curated(&root.path().join("shipped"), "com.example.App.json", "Shipped Tool", "app.tool");
    let _snake = snake_in(&bus, root.path());
    let app = gmenu_app(&bus);
    let c = Client { conn: bus.connect() };

    // The shipped menu, whole: the app's own Gadgets menu is not shown.
    let reply = focus_gmenu(&c, &app, APP);
    assert_eq!(top_labels(&reply), ["App", "File", "Edit", "View", "Tools", "Window", "Help"]);
    let tools = c.open("k:other:0");
    assert_eq!(labels(&tools), ["Shipped Tool"]);
    // The App menu's shell builtins, Hide Others among them (R3-4).
    assert_eq!(labels(&c.open("k:app")), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    // Its action is the app's exported one, run by x:.
    assert_eq!(entry(&tools, "Shipped Tool")["id"], "x:app.tool");
    c.activate("x:app.tool", "app.tool");
    wait_log(&app.log, "Activate app.tool");

    // The user's file wins whole over the shipped one. (Another app in
    // between gets the exported menu, the only menu it has.)
    curated(&bus.home().join(".config/escapefromny/menus"), "app.json", "Mine", "app.frob");
    let other = focus_gmenu(&c, &app, "org.other.Thing");
    assert_eq!(top_labels(&other)[4], "Gadgets");
    let starts = || app.log.lock().unwrap().iter().filter(|l| l.starts_with("Start")).count();
    let before = starts();
    focus_gmenu(&c, &app, APP);
    let tools = c.open("k:other:0");
    assert_eq!(labels(&tools), ["Mine"]);
    // The exported menu is not read at all: the curated menu won whole.
    assert_eq!(starts(), before);
    // The shipped menu's action is no longer offered.
    c.activate("x:app.tool", "app.tool");
    c.activate("x:app.frob", "app.frob");
    wait_log(&app.log, "Activate app.frob");
    assert_eq!(app.log.lock().unwrap().iter().filter(|l| *l == "Activate app.tool").count(), 1);
}

#[test]
fn a_broken_user_file_falls_back_to_the_shipped_one() {
    let bus = Bus::new("res-bad");
    let root = tempfile::tempdir().unwrap();
    curated(&root.path().join("shipped"), "com.example.App.json", "Shipped Tool", "app.tool");
    let user = bus.home().join(".config/escapefromny/menus");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(user.join("com.example.App.json"), r#"{"format": 2, "menus": [{"role": "nope"}]}"#).unwrap();
    let mut snake = snake_in(&bus, root.path());
    let app = gmenu_app(&bus);
    let c = Client { conn: bus.connect() };
    focus_gmenu(&c, &app, APP);
    assert_eq!(labels(&c.open("k:other:0")), ["Shipped Tool"]);
    let err = snake.stderr();
    assert!(err.contains("[curated] skipped") && err.contains("unknown role"), "{err}");
}

#[test]
fn an_exported_menu_wins_over_the_harvest() {
    let bus = Bus::new("res-exp");
    let root = tempfile::tempdir().unwrap();
    harvest_support::write_app(root.path());
    let _snake = snake_in(&bus, root.path());
    let app = gmenu_app(&bus);
    let c = Client { conn: bus.connect() };
    let reply = focus_gmenu(&c, &app, APP);
    // The app is named by its desktop file's Name (B1-15).
    assert_eq!(top_labels(&reply), ["Example", "File", "Edit", "View", "Gadgets", "Window", "Help"]);
    assert_eq!(labels(&c.open("k:other:0")), ["Frob"]);
    // No harvest was needed, so none ran.
    assert!(!root.path().join("cache/escapefromny").exists());
}

#[test]
fn the_harvest_and_the_layout_table_fill_the_frame() {
    let bus = Bus::new("res-hrv");
    let root = tempfile::tempdir().unwrap();
    harvest_support::write_app(root.path());
    let _snake = snake_in(&bus, root.path());
    let app = ActionsApp::new(&bus.address, vec![("app.new-window", action(true, "", None)), ("app.about", action(true, "", None))]);
    let c = Client { conn: bus.connect() };
    let name = app.unique_name();
    let window = Window { app_id: APP, bus_name: &name, app_actions_path: APP_PATH, win_actions_path: WIN_PATH, ..Window::default() };
    let reply = c.focus(&window);
    assert_eq!(top_labels(&reply), ["Example", "File", "Edit", "View", "Window", "Help"]);
    // Harvested once, and cached under XDG_CACHE_HOME.
    assert!(root.path().join("cache/escapefromny/harvest").is_dir());

    let file = c.open("k:file");
    // The main menu's File items (by their actions), then L1's Print (from
    // the shortcuts dialog's title), then the baseline. Sort By and Export
    // have no role of their own and share a section with Fullscreen: View
    // (B1-6, items placed one by one).
    assert_eq!(labels(&file), ["New Window", "Open…", "Save As...", "—", "Print…", "—", "Close Window"]);
    let view = c.open("k:view");
    assert_eq!(labels(&view)[..3], ["Sort By", "Export", "—"]);
    let new = entry(&file, "New Window");
    assert_eq!((new["id"].as_str(), new["enabled"].as_bool()), (Some("x:app.new-window"), Some(true)));
    // win.open: not exported, and AT-SPI is not running here, so its
    // action cannot be checked and its keystroke (from the shortcuts
    // dialog, by title) runs it.
    let open = entry(&file, "Open…");
    assert_eq!((open["accel"].as_str(), open["id"].as_str(), open["enabled"].as_bool()), (Some("<Primary>o"), Some(""), Some(true)));
    // An action with a target and no keystroke cannot run without the
    // app's exported action: shown disabled.
    let sort = entry(&view, "Sort By");
    assert_eq!(sort["children"][0]["enabled"], false);
    let app_menu = c.open("k:app");
    assert_eq!(entry(&app_menu, "About Example")["id"], "x:app.about");
    // The App menu's shell builtins after the app's items (R3-4).
    let app_labels = labels(&app_menu);
    assert_eq!(app_labels[app_labels.len() - 6..], ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(entry(&app_menu, "Hide Others")["builtin"], "hide-others");
    c.activate("x:app.new-window", "app.new-window");
    assert_eq!(app.logged("Activate"), ["Activate app.new-window [] []"]);
    // An app action its menu does not show is refused.
    c.activate("x:app.quit", "app.quit");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(app.logged("Activate").len(), 1);
}

#[test]
fn with_nothing_else_the_standard_menu_and_defaults() {
    let bus = Bus::new("res-std");
    let root = tempfile::tempdir().unwrap();
    harvest_support::write_app(root.path());
    let _snake = snake_in(&bus, root.path());
    let app = ActionsApp::new(&bus.address, vec![("app.about", action(true, "", None))]);
    let c = Client { conn: bus.connect() };
    let name = app.unique_name();
    let window = Window { app_id: "org.example.Unknown", bus_name: &name, app_actions_path: APP_PATH, ..Window::default() };
    c.focus(&window);
    let app_menu = c.open("k:app");
    assert_eq!(entry(&app_menu, "About")["id"], "x:app.about");
    // The defaults' New is there.
    assert!(labels(&c.open("k:file")).contains(&"New".to_string()), "{:?}", labels(&c.open("k:file")));
}
