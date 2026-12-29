//! Menus snake is told of by hauk, for a window of the shell's, and those
//! an app registers itself, which are known by its process.

mod bus_support;
mod fake_app;

use std::sync::mpsc::Receiver;
use std::time::Duration;

use bus_support::*;
use fake_app::client::*;
use fake_app::*;
use serde_json::Value as Json;

const SHORT: Duration = Duration::from_millis(700);

fn tree(menu: &'static str) -> Node {
    node(0, "", &[], vec![node(1, menu, &[], vec![node(10, "New", &["Control", "n"], vec![])])])
}

struct Rig {
    c: Client,
    _snake: Snake,
    bus: Bus,
}

impl Rig {
    fn new(name: &str) -> Rig {
        let bus = Bus::new(name);
        let snake = bus.snake();
        bus.wait_owned(SNAKE);
        Rig { c: Client { conn: bus.connect() }, _snake: snake, bus }
    }

    fn app(&self, menu: &'static str) -> DbusmenuApp {
        DbusmenuApp::new(&self.bus.address, tree(menu))
    }

    /// What the bar has for window `id` of process `pid`.
    fn focus(&self, id: u32, pid: u32) -> Vec<String> {
        let body = ("org.example.Late", "Title", id, pid, "", "", "", "", "");
        let reply = self
            .c
            .conn
            .call_method(Some(SNAKE), "/com/escapefromny/snake", Some(SNAKE), "FocusChanged", &body)
            .unwrap();
        let reply: Json = serde_json::from_str(&reply.body().deserialize::<String>().unwrap()).unwrap();
        top_labels(&reply)
    }

    /// As hauk does.
    fn say(&self, window: u32, service: &str, path: &str) {
        let windows = "com.escapefromny.snake.Windows";
        self.c
            .conn
            .call_method(Some(SNAKE), "/com/escapefromny/snake", Some(windows), "SetWindowMenu", &(window, service, path))
            .unwrap();
    }

    fn say_app(&self, window: u32, app: &DbusmenuApp) {
        self.say(window, app.conn.unique_name().unwrap(), DBUSMENU_PATH);
    }
}

fn has(labels: &[String], menu: &str) -> bool {
    labels.iter().any(|l| l == menu)
}

fn changes(changed: &Receiver<()>) {
    changed.recv_timeout(Duration::from_secs(5)).expect("MenusChanged");
}

fn stays(changed: &Receiver<()>) {
    assert!(changed.recv_timeout(SHORT).is_err(), "MenusChanged");
}

#[test]
fn each_window_has_the_menu_said_for_it() {
    let r = Rig::new("window-menus");
    let (a, b) = (r.app("Agents"), r.app("Birds"));
    r.say_app(5, &a);
    r.say_app(6, &b);
    // Both are of this process, and one has registered itself.
    a.register(1);
    let me = std::process::id();
    assert!(has(&r.focus(5, me), "Agents"));
    assert!(has(&r.focus(6, me), "Birds"));
    assert!(!has(&r.focus(7, 1), "Agents"));
}

#[test]
fn the_bar_follows_what_is_said_of_the_window_with_the_focus() {
    let r = Rig::new("window-menus-focus");
    let (a, b) = (r.app("Agents"), r.app("Birds"));
    assert!(!has(&r.focus(5, 1), "Agents"));
    let changed = r.c.menus_changed();

    r.say_app(5, &a);
    changes(&changed);
    assert!(has(&r.focus(5, 1), "Agents"));
    // Said again, and of another window.
    r.say_app(5, &a);
    r.say_app(6, &b);
    stays(&changed);

    r.say_app(5, &b);
    changes(&changed);
    assert!(has(&r.focus(5, 1), "Birds"));

    r.say(5, "", "");
    changes(&changed);
    assert!(!has(&r.focus(5, 1), "Birds"));
    r.say(5, "", "");
    r.say(5, "not a name", "nor a path");
    stays(&changed);
    assert!(!has(&r.focus(5, 1), "Birds"));
}

#[test]
fn a_menu_registered_under_the_focus_comes_up() {
    let r = Rig::new("late-register");
    // The fake app is in this process.
    let me = std::process::id();
    assert!(!has(&r.focus(5, me), "Agents"));
    let changed = r.c.menus_changed();
    let app = r.app("Agents");
    app.register(1);
    changes(&changed);
    assert!(has(&r.focus(5, me), "Agents"));

    r.focus(5, 1);
    r.app("Birds").register(1);
    stays(&changed);
}

/// Electron counts its windows itself, and says when one is gone.
#[test]
fn the_last_menu_still_there_is_the_processs() {
    let r = Rig::new("unregister");
    let me = std::process::id();
    let (a, b) = (r.app("Agents"), r.app("Birds"));
    a.register(1);
    b.register(1);
    assert!(has(&r.focus(500, me), "Birds"));
    b.unregister(1);
    assert!(has(&r.focus(500, me), "Agents"));
    a.unregister(1);
    assert!(!has(&r.focus(500, me), "Agents"));
}
