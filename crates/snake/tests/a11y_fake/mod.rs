//! A fake accessibility stack for a real snake, all on private buses: a
//! session bus (bus_support) where a fake `org.a11y.Bus` hands out the
//! address of a second private bus, the "a11y bus", which holds a fake
//! AT-SPI registry and one fake app (zbus objects in this process, so its
//! pid is the test's) with one frame per window. The test drives each
//! frame: its title, whether the window is active, the GAction names it
//! lists, and it records every DoAction. Only dbus-daemons and snake are
//! started, so this runs in plain `cargo test`.
//!
//! Each frame is ACTIVE and FOCUSED while its window is active, so A1
//! captures it as the focus and offers widget-scoped actions it lists. A
//! window that is not active makes A1 wait: `focus_in` up to 1 s for it to
//! become active, a widget-scoped activation up to 500 ms (then
//! NotOnFocus, A1-11).
#![allow(dead_code)]

mod child;
mod client;
pub mod slow_harvest;

pub use client::*;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value as Json;
use zbus::blocking::{connection, Connection, MessageIterator};
use zbus::zvariant::OwnedObjectPath;
use zbus::MatchRule;

use crate::bus_support::{Bus, Snake, SNAKE};

const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ACTION: &str = "org.a11y.atspi.Action";
const STATE_ACTIVE: u32 = 1 << 1;
const STATE_FOCUSED: u32 = 1 << 12;
const PATH: &str = "/com/escapefromny/snake";
const IFACE: &str = "com.escapefromny.snake";

/// One window's frame, as the test drives it.
#[derive(Default)]
pub struct Frame {
    pub title: String,
    pub active: AtomicBool,
    pub actions: Mutex<Vec<String>>,
    /// The action names DoAction ran.
    pub done: Mutex<Vec<String>>,
    /// Object paths of the frame's children (`World::add_child`).
    pub children: Mutex<Vec<String>>,
}

impl Frame {
    pub fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::SeqCst);
    }

    pub fn list(&self, names: &[&str]) {
        *self.actions.lock().unwrap() = names.iter().map(|n| n.to_string()).collect();
    }

    pub fn done(&self) -> Vec<String> {
        self.done.lock().unwrap().clone()
    }
}

struct AppRoot {
    frames: usize,
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl AppRoot {
    fn get_children(&self, #[zbus(connection)] c: &zbus::Connection) -> Vec<(String, OwnedObjectPath)> {
        let me = c.unique_name().unwrap().to_string();
        (0..self.frames).map(|i| (me.clone(), OwnedObjectPath::try_from(format!("/f{i}")).unwrap())).collect()
    }
    fn get_role(&self) -> u32 {
        75
    }
    fn get_interfaces(&self) -> Vec<String> {
        vec![ACCESSIBLE.into()]
    }
    fn get_state(&self) -> Vec<u32> {
        vec![0, 0]
    }
    #[zbus(property)]
    fn name(&self) -> String {
        "fake".into()
    }
}

struct FrameNode(Arc<Frame>);

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl FrameNode {
    fn get_children(&self, #[zbus(connection)] c: &zbus::Connection) -> Vec<(String, OwnedObjectPath)> {
        let me = c.unique_name().unwrap().to_string();
        self.0.children.lock().unwrap().iter().map(|p| (me.clone(), OwnedObjectPath::try_from(p.as_str()).unwrap())).collect()
    }
    fn get_role(&self) -> u32 {
        23
    }
    fn get_interfaces(&self) -> Vec<String> {
        vec![ACCESSIBLE.into(), ACTION.into()]
    }
    fn get_state(&self) -> Vec<u32> {
        let on = self.0.active.load(Ordering::SeqCst);
        vec![if on { STATE_ACTIVE | STATE_FOCUSED } else { 0 }, 0]
    }
    #[zbus(property)]
    fn name(&self) -> String {
        self.0.title.clone()
    }
}

struct FrameActions(Arc<Frame>);

#[zbus::interface(name = "org.a11y.atspi.Action")]
impl FrameActions {
    fn get_actions(&self) -> Vec<(String, String, String)> {
        self.0.actions.lock().unwrap().iter().map(|n| (n.clone(), String::new(), String::new())).collect()
    }
    fn do_action(&self, index: i32) -> bool {
        let name = self.0.actions.lock().unwrap().get(index as usize).cloned();
        name.map(|n| self.0.done.lock().unwrap().push(n)).is_some()
    }
}

struct Registry {
    app: String,
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Registry {
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        vec![(self.app.clone(), OwnedObjectPath::try_from(ROOT).unwrap())]
    }
}

struct A11yBus(String);

#[zbus::interface(name = "org.a11y.Bus")]
impl A11yBus {
    fn get_address(&self) -> String {
        self.0.clone()
    }
}

/// snake and the fake stack. Fields drop in order: the client and snake
/// first, the buses last.
pub struct World {
    pub client: Connection,
    pub snake: Snake,
    a11y_owner: Option<Connection>,
    _registry: Option<Connection>,
    _app: Option<Connection>,
    pub frames: Vec<Arc<Frame>>,
    _a11y: Option<Bus>,
    pub session: Bus,
}

impl World {
    /// A world with one window per title (window ids 1, 2, ...), every
    /// window active and listing nothing, and `curated` (app id, v2 JSON)
    /// as the user's curated menus.
    pub fn start(tag: &str, titles: &[&str], curated: &[(&str, &str)]) -> World {
        World::start_with(tag, titles, curated, &[])
    }

    /// As `start`, on a session bus whose bus-activatable services are
    /// `services` (name, command line; see `Bus::with_services`).
    pub fn start_with(tag: &str, titles: &[&str], curated: &[(&str, &str)], services: &[(&str, &str)]) -> World {
        let session = Bus::with_services(&format!("{tag}s"), services);
        let a11y = Bus::new(&format!("{tag}a"));
        let menus = session.home().join(".config/escapefromny/menus");
        std::fs::create_dir_all(&menus).unwrap();
        for (app_id, json) in curated {
            std::fs::write(menus.join(format!("{app_id}.json")), json).unwrap();
        }
        let shipped = session.path("shipped");
        std::fs::create_dir_all(&shipped).unwrap();
        let frames: Vec<Arc<Frame>> = titles
            .iter()
            .map(|t| Arc::new(Frame { title: t.to_string(), active: AtomicBool::new(true), ..Frame::default() }))
            .collect();
        let mut app = connection::Builder::address(a11y.address.as_str()).unwrap();
        app = app.serve_at(ROOT, AppRoot { frames: frames.len() }).unwrap();
        for (i, f) in frames.iter().enumerate() {
            let path = OwnedObjectPath::try_from(format!("/f{i}")).unwrap();
            app = app.serve_at(path.clone(), FrameNode(f.clone())).unwrap();
            app = app.serve_at(path, FrameActions(f.clone())).unwrap();
        }
        let app = app.build().unwrap();
        let registry = connection::Builder::address(a11y.address.as_str())
            .unwrap()
            .name("org.a11y.atspi.Registry")
            .unwrap()
            .serve_at(ROOT, Registry { app: app.unique_name().unwrap().to_string() })
            .unwrap()
            .build()
            .unwrap();
        let owner = connection::Builder::address(session.address.as_str())
            .unwrap()
            .name("org.a11y.Bus")
            .unwrap()
            .serve_at("/org/a11y/bus", A11yBus(a11y.address.clone()))
            .unwrap()
            .build()
            .unwrap();
        let snake = session.snake_logged(&[("SNAKE_SHIPPED_MENUS_DIR", shipped.to_str().unwrap())]);
        session.wait_owned(SNAKE);
        let client = session.connect();
        let (a11y_owner, _registry, _app, _a11y) = (Some(owner), Some(registry), Some(app), Some(a11y));
        World { client, snake, a11y_owner, _registry, _app, frames, _a11y, session }
    }

    /// The window with id `window_id` (1-based).
    pub fn frame(&self, window_id: u32) -> &Frame {
        &self.frames[window_id as usize - 1]
    }

    /// The accessibility bus stops: nothing owns org.a11y.Bus any more
    /// (the a11y bus itself, and snake's connection to it, stay).
    pub fn a11y_off(&mut self) {
        self.a11y_owner = None;
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.session.owner("org.a11y.Bus").is_some() {
            assert!(Instant::now() < deadline, "org.a11y.Bus kept its owner");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The whole accessibility stack stops, as when the launcher exits:
    /// org.a11y.Bus loses its owner, and the registry, the app and the
    /// a11y bus itself go (snake's connection to it breaks).
    pub fn a11y_gone(&mut self) {
        self.a11y_off();
        (self._registry, self._app) = (None, None);
        self._a11y = None;
    }

    fn call(&self, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> String {
        call(&self.client, method, body)
    }

    /// FocusChanged for window `window_id` of `app_id`, with the test's pid
    /// (the fake app's) and no exported menu.
    pub fn focus(&self, app_id: &str, window_id: u32) -> Json {
        let title = self.frame(window_id).title.clone();
        let body = (app_id, title.as_str(), window_id, std::process::id(), "", "", "", "", "");
        serde_json::from_str(&self.call("FocusChanged", &body)).unwrap()
    }

    pub fn open(&self, submenu_id: &str) -> Vec<Json> {
        let json: Json = serde_json::from_str(&self.call("OpenSubmenu", &(submenu_id,))).unwrap();
        json["items"].as_array().unwrap().clone()
    }

    /// ActivateItem's reply: "" or the keystroke to send instead.
    pub fn activate(&self, id: &str, action: &str) -> String {
        self.call("ActivateItem", &(id, action))
    }

    /// A receiver that gets a message for every MenusChanged snake emits.
    pub fn menus_changed(&self) -> mpsc::Receiver<()> {
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(IFACE)
            .unwrap()
            .member("MenusChanged")
            .unwrap()
            .build();
        let iter = MessageIterator::for_match_rule(rule, &self.client, None).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for msg in iter {
                if msg.is_err() || tx.send(()).is_err() {
                    return;
                }
            }
        });
        rx
    }

    /// snake's log so far.
    pub fn log(&self) -> String {
        self.session.snake_out()
    }
}
