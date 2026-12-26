//! What the empty-export tests share (gtk4-inject-r3 G2): a logged snake
//! that finds the fixture app's harvest, a GMenu app focused as that app,
//! and the waits.
#![allow(dead_code)]

use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use serde_json::Value as Json;

use crate::bus_support::*;
use crate::fake_app::client::*;
use crate::fake_app::*;
use crate::harvest_support;

pub const APP: &str = "com.example.App";
/// The harvest's frame (`harvest_support::write_app`, as in resolution.rs).
pub const HARVESTED: [&str; 6] = ["Example", "File", "Edit", "View", "Window", "Help"];
/// The exported frame of `gadgets()`.
pub const EXPORTED: [&str; 7] = ["Example", "File", "Edit", "View", "Gadgets", "Window", "Help"];
pub const FELL_THROUGH: &str = "the exported menu has no items: resolving as if the app exported none";

/// A logged snake that finds the fixture app's desktop file and binary.
pub fn snake_in(bus: &Bus, root: &Path) -> Snake {
    harvest_support::write_app(root);
    let s = |p: &str| root.join(p).display().to_string();
    let snake = bus.snake_logged(&[("XDG_DATA_DIRS", &s("share")), ("XDG_CACHE_HOME", &s("cache")), ("PATH", &s("bin"))]);
    bus.wait_owned(SNAKE);
    snake
}

pub fn app(bus: &Bus, menus: Vec<Menu>) -> GMenuApp {
    GMenuApp::new(&bus.address, menus, &[("app.new-window", true, None), ("app.frob", true, None)])
}

pub fn focus(c: &Client, app: &GMenuApp) -> Json {
    let name = app.unique_name();
    c.focus(&Window { app_id: APP, bus_name: &name, menubar_path: MENUBAR, app_actions_path: APP_PATH, win_actions_path: WIN_PATH, ..Window::default() })
}

pub fn gadgets() -> Vec<Menu> {
    vec![(0, 0, vec![submenu("_Gadgets", 1, 0)]), (1, 0, vec![item("Frob", "app.frob")])]
}

/// A menubar of one menu, Gadgets, with nothing in it yet.
pub fn hollow_gadgets() -> Vec<Menu> {
    vec![(0, 0, vec![submenu("_Gadgets", 1, 0)]), (1, 0, vec![])]
}

/// Waits up to 5 s for `cond`.
pub fn wait_until(what: &str, cond: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !cond() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn logged(bus: &Bus, line: &str) -> usize {
    bus.snake_out().matches(line).count()
}

pub fn got_one(rx: &Receiver<()>, within: Duration) -> bool {
    rx.recv_timeout(within).is_ok()
}

pub fn drain(rx: &Receiver<()>) {
    while rx.try_recv().is_ok() {}
}

/// How many times `app` was sent a call starting with `what`.
pub fn calls(app: &GMenuApp, what: &str) -> usize {
    app.log.lock().unwrap().iter().filter(|l| l.starts_with(what)).count()
}

/// The harvest's frame, its File menu run by the app's exported action.
pub fn assert_harvest(c: &Client, reply: &Json, bus: &Bus) {
    assert_eq!(entry(&harvest_file(c, reply, bus), "New Window")["id"], "x:app.new-window");
}

/// The harvest's frame and its File menu (the main menu's New Window,
/// L1's Print), which the standard menu does not have.
pub fn harvest_file(c: &Client, reply: &Json, bus: &Bus) -> Vec<Json> {
    assert_eq!(top_labels(reply), HARVESTED, "{}", bus.snake_out());
    let file = c.open("k:file");
    let want = ["New Window", "Open…"].map(String::from);
    assert_eq!(labels(&file).get(..2), Some(&want[..]), "{file:?}\n{}", bus.snake_out());
    file
}

/// The exported `gadgets()` frame, its menu run by the app.
pub fn assert_exported(c: &Client, reply: &Json, bus: &Bus) {
    assert_eq!(top_labels(reply), EXPORTED, "{}", bus.snake_out());
    assert!(reply.get("source_empty").is_none(), "{reply}");
    assert_eq!(labels(&c.open("k:other:0")), ["Frob"]);
}
