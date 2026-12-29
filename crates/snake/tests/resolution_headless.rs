//! Resolution steps 3 and 4 end to end: a real snake on the harness's
//! private session bus, with its accessibility bus running, against the
//! GTK3 menu fixture on broadwayd (step 3, n: items) and the GTK4 fixture
//! under a headless gnome-shell with a harvested main menu (step 4, a:
//! items). Opt-in, like every harness test:
//! `SNAKE_HEADLESS_TESTS=1 cargo test --test resolution_headless -- --ignored`.

mod atspi_support;
mod harvest_support;

use std::time::{Duration, Instant};

use atspi_support::{a11y, enabled, Display, Fixture, Harness, APP_ID, TITLE};
use harvest_support::{ElfBuilder, GResourceBuilder};
use serde_json::Value as Json;
use zbus::blocking::Connection;

const SNAKE: &str = "com.escapefromny.snake";
const PATH: &str = "/com/escapefromny/snake";

struct Snake {
    conn: Connection,
}

impl Snake {
    /// Starts snake in the harness (its group, its buses, its HOME) and
    /// waits for its name.
    fn start(h: &mut Harness, extra: &[(&str, &str)]) -> Snake {
        h.spawn_daemon("snake", &[env!("CARGO_BIN_EXE_snake")], extra);
        let conn = h.session();
        let dbus = zbus::blocking::fdo::DBusProxy::new(&conn).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !dbus.name_has_owner(SNAKE.try_into().unwrap()).unwrap() {
            assert!(Instant::now() < deadline, "snake never took its name\n{}", h.logs());
            std::thread::sleep(Duration::from_millis(20));
        }
        Snake { conn }
    }

    fn call(&self, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> String {
        let reply = self.conn.call_method(Some(SNAKE), PATH, Some(SNAKE), method, body).unwrap();
        reply.body().deserialize::<String>().unwrap()
    }

    fn focus(&self, pid: u32) -> Json {
        let body = (APP_ID, TITLE, 1u32, pid, "", "", "", "", "");
        serde_json::from_str(&self.call("FocusChanged", &body)).unwrap()
    }

    fn open(&self, id: &str) -> Vec<Json> {
        let json: Json = serde_json::from_str(&self.call("OpenSubmenu", &(id,))).unwrap();
        json["items"].as_array().unwrap().clone()
    }

    fn activate(&self, id: &str, action: &str) -> String {
        self.call("ActivateItem", &(id, action))
    }

    /// A receiver that gets a message for every MenusChanged.
    fn menus_changed(&self) -> std::sync::mpsc::Receiver<()> {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(SNAKE)
            .unwrap()
            .member("MenusChanged")
            .unwrap()
            .build();
        let iter = zbus::blocking::MessageIterator::for_match_rule(rule, &self.conn, None).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for msg in iter {
                if msg.is_err() || tx.send(()).is_err() {
                    return;
                }
            }
        });
        rx
    }
}

fn find(items: &[Json], label: &str) -> Json {
    fn walk(items: &[Json], label: &str) -> Option<Json> {
        items.iter().find_map(|i| {
            if i["label"] == label && i["type"] == "item" {
                Some(i.clone())
            } else {
                walk(i["children"].as_array().map_or(&[][..], |v| v), label)
            }
        })
    }
    walk(items, label).unwrap_or_else(|| panic!("no {label} in {items:?}"))
}

fn top(reply: &Json) -> Vec<(String, String)> {
    reply["items"].as_array().unwrap().iter().map(|i| (i["label"].as_str().unwrap().into(), i["submenu_id"].as_str().unwrap().into())).collect()
}

/// The frame menu labelled `label`'s items.
fn menu(s: &Snake, reply: &Json, label: &str) -> Vec<Json> {
    let id = top(reply).into_iter().find(|(l, _)| l == label).unwrap_or_else(|| panic!("no menu {label}: {:?}", top(reply))).1;
    s.open(&id)
}

fn a11y_off(h: &Harness) -> bool {
    !a11y::status(&h.session(), "IsEnabled").unwrap()
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn gtk3_menus_fill_the_frame_and_run_by_their_nodes() {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    let Some(mut h) = Harness::start(Display::Broadway) else { return };
    let f: Fixture = h.spawn_fixture("gtk3_menu");
    let s = Snake::start(&mut h, &[("XDG_DATA_DIRS", "/nonexistent")]);
    assert!(a11y_off(&h));

    // R4-1: the first frame does not wait for G1's read of the window; the
    // read's update (MenusChanged) does, and the extension's refetch gets
    // the GTK3 menus.
    let changed = s.menus_changed();
    let first = s.focus(f.pid);
    let labels: Vec<String> = top(&first).into_iter().map(|(l, _)| l).collect();
    assert!(!labels.contains(&"Tools".to_string()), "{labels:?}\n{}", h.logs());
    changed.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("no update\n{}", h.logs()));
    let reply = s.focus(f.pid);
    let labels: Vec<String> = top(&reply).into_iter().map(|(l, _)| l).collect();
    assert!(labels.contains(&"Tools".to_string()), "{labels:?}\n{}", h.logs());
    // "Main Menu" says what the button is, not what is in it: its items go
    // to the frame's menus (none votes, so View).
    assert!(!labels.contains(&"Main Menu".to_string()), "{labels:?}\n{}", h.logs());
    // RB2-1: the GtkMenuToolButton's arrow menu has no title of the app's,
    // only GTK's default name "Menu": untitled, so no top-level "Menu", and
    // its one section (no action name, key or state to vote) goes to View.
    assert!(!labels.contains(&"Menu".to_string()), "{:?}", top(&reply));
    let tool = find(&menu(&s, &reply, "View"), "Tool Item");
    assert!(tool["id"].as_str().unwrap().starts_with("n:/"), "{tool}");
    let main = menu(&s, &reply, "View");
    let poke = find(&main, "Poke");
    let id = poke["id"].as_str().unwrap().to_string();
    assert!(id.starts_with("n:/"), "{poke}");
    assert_eq!(poke["enabled"], true);
    let gated = find(&main, "Gated Thing");
    assert_eq!(gated["enabled"], false);

    assert_eq!(s.activate(&id, poke["action"].as_str().unwrap()), "");
    assert!(f.wait_line("poke", 1), "{}", h.logs());
    // Never offered: a forged node, or the offered id with another action.
    s.activate("n:/org/a11y/atspi/accessible/999999", "/org/a11y/atspi/accessible/999999");
    s.activate(&id, "/org/a11y/atspi/accessible/1");
    // The state is read on open: unlocking enables Gated Thing.
    let unlock = find(&main, "Unlock Gated");
    s.activate(unlock["id"].as_str().unwrap(), unlock["action"].as_str().unwrap());
    assert!(f.wait_line("unlock", 1));
    let gated = find(&menu(&s, &reply, "View"), "Gated Thing");
    assert_eq!(gated["enabled"], true);
    s.activate(gated["id"].as_str().unwrap(), gated["action"].as_str().unwrap());
    assert!(f.wait_line("gated", 1));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(f.count("poke"), 1, "{:?}", f.lines());
    assert!(!f.lines().iter().any(|l| l.starts_with("shown")), "{:?}", f.lines());
    assert!(a11y_off(&h), "a11y still off after");
    h.shutdown().unwrap();
}

/// The fixture's "binary": an ELF whose resources hold its main menu.
fn fixture_app(root: &std::path::Path) {
    let ui = r#"<?xml version="1.0"?><interface><menu id="primary_menu"><section>
      <item><attribute name="label">_Ping</attribute><attribute name="action">win.ping</attribute></item>
      <item><attribute name="label">_Gated</attribute><attribute name="action">win.gated</attribute></item>
      <item><attribute name="label">_Toggle Gate</attribute><attribute name="action">win.toggle-gate</attribute></item>
      <item><attribute name="label">P_oke</attribute><attribute name="action">panel.poke</attribute></item>
      <item><attribute name="label">_Hello</attribute><attribute name="action">app.hello</attribute></item>
    </section></menu></interface>"#;
    let bundle = GResourceBuilder::new().file("/org/example/SnakeFixture/window.ui", ui.as_bytes()).build();
    let elf = ElfBuilder::new().section(".text", &[0; 4]).section(".gresource.fixture", &bundle).build();
    let exe = root.join("bin/snake-fixture");
    harvest_support::write_exe(&exe, &elf);
    harvest_support::write_desktop(root, APP_ID, &format!("[Desktop Entry]\nName=Snake Fixture\nExec={}\nType=Application\n", exe.display()));
}

#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn a_gtk4_harvest_runs_live_atspi_actions_and_greys_absent_ones() {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return;
    }
    let Some(mut h) = Harness::start(Display::Shell) else { return };
    let f: Fixture = h.spawn_fixture("gtk4");
    let root = tempfile::tempdir().unwrap();
    fixture_app(root.path());
    let share = root.path().join("share").display().to_string();
    let s = Snake::start(&mut h, &[("XDG_DATA_DIRS", &share)]);
    assert!(a11y_off(&h));

    let reply = s.focus(f.pid);
    // AppName is named for the app: its desktop file's Name (B1-15). The
    // main menu has no standard command and no vote, so its untitled
    // section goes to View, never to a second menu named for the app (F2).
    let labels: Vec<(String, String)> = top(&reply);
    assert_eq!(
        labels[0],
        ("Snake Fixture".to_string(), "k:app".to_string()),
        "{labels:?}"
    );
    let ids: Vec<&str> = labels.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"], "{labels:?}\n{}", h.logs());
    let items = s.open("k:view");
    let ping = find(&items, "Ping");
    assert_eq!((ping["id"].as_str(), ping["enabled"].as_bool()), (Some("a:win.ping"), Some(true)), "{}", h.logs());
    // Known to the app (its own menu) and absent now: disabled (L1-4).
    assert_eq!(find(&items, "Gated")["enabled"], false);
    // The widget-class action on a child widget, found by the walk.
    assert_eq!(find(&items, "Poke")["id"], "a:panel.poke");
    // app.hello runs only exported, and this window exports nothing.
    assert_eq!(find(&items, "Hello")["enabled"], false);

    assert_eq!(s.activate("a:win.ping", "win.ping"), "");
    assert!(f.wait_line("win.ping", 1), "{}", h.logs());
    s.activate("a:panel.poke", "panel.poke");
    assert!(f.wait_line("panel.poke", 1));
    // Live: the gate opens, and the next open shows Gated enabled.
    s.activate("a:win.toggle-gate", "win.toggle-gate");
    assert!(f.wait_line("gate on", 1));
    let gated = find(&s.open("k:view"), "Gated");
    assert_eq!((gated["id"].as_str(), gated["enabled"].as_bool()), (Some("a:win.gated"), Some(true)));
    s.activate("a:win.gated", "win.gated");
    assert!(f.wait_line("win.gated", 1));
    // Never offered: refused before AT-SPI is asked.
    s.activate("a:win.with-param", "win.with-param");
    s.activate("a:win.flag", "win.flag");
    std::thread::sleep(Duration::from_millis(300));
    assert!(!f.lines().iter().any(|l| l == "win.with-param" || l.starts_with("flag=")), "{:?}", f.lines());
    assert!(a11y_off(&h), "a11y still off after");
    h.shutdown().unwrap();
}
