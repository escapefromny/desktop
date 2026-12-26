//! Fake apps for the frame's bus tests: one exporting a GMenuModel
//! (org.gtk.Menus plus org.gtk.Actions on app and window paths), one
//! registering a dbusmenu with snake's Registrar. Each records what snake
//! asks of it, and lives on the tests' private bus only.
#![allow(dead_code)]

pub mod actions;
pub mod busy;
pub mod client;
mod dbusmenu;
pub mod typed;

#[allow(unused_imports)]
pub use dbusmenu::*;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::blocking::{connection, Connection};
use zbus::interface;
use zbus::zvariant::{OwnedValue, Signature, Value};

pub const MENUBAR: &str = "/org/example/fake/menus/menubar";
pub const APP_PATH: &str = "/org/example/fake";
pub const WIN_PATH: &str = "/org/example/fake/window/1";
pub const DBUSMENU_PATH: &str = "/MenuBar/1";

/// What a fake app was asked to do, in order.
pub type Log = Arc<Mutex<Vec<String>>>;

pub fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
    OwnedValue::try_from(v.into()).unwrap()
}

// -- GMenuModel ----------------------------------------------------------

pub type Entry = HashMap<String, OwnedValue>;

/// One menu of a GMenuModel: (group, menu, items).
pub type Menu = (u32, u32, Vec<Entry>);

pub fn item(label: &str, action: &str) -> Entry {
    HashMap::from([("label".into(), ov(label)), ("action".into(), ov(action))])
}

pub fn with_accel(mut e: Entry, accel: &str) -> Entry {
    e.insert("accel".into(), ov(accel));
    e
}

pub fn submenu(label: &str, group: u32, menu: u32) -> Entry {
    HashMap::from([("label".into(), ov(label)), (":submenu".into(), ov((group, menu)))])
}

/// An item whose action takes a parameter: `target` is what Activate gets
/// and what a radio's state is compared with.
pub fn with_target<'a>(mut e: Entry, target: impl Into<Value<'a>>) -> Entry {
    e.insert("target".into(), ov(target));
    e
}

pub fn section(group: u32, menu: u32) -> Entry {
    HashMap::from([(":section".into(), ov((group, menu)))])
}

/// The app's menus, which `GMenuApp::set_menus` may replace, and how
/// many times each group is subscribed (Start minus End), as GLib's
/// exporter counts them.
type Shared = Arc<Mutex<Vec<Menu>>>;
type Subscribed = Arc<Mutex<HashMap<u32, i64>>>;

#[derive(Default)]
struct Menus {
    menus: Shared,
    subscribed: Subscribed,
    log: Log,
    block_ms: Arc<AtomicU64>,
    /// Which Start (1-based) blocks first, 0 for every one.
    block_from: Arc<AtomicU64>,
    starts: Arc<AtomicU64>,
    /// Menus that replace the app's, with no signal, once the next End is
    /// answered (`GMenuApp::fill_after_next_end`).
    fill_at_end: Arc<Mutex<Option<Vec<Menu>>>>,
}

/// Blocks the app's whole connection for `ms`, as a busy main loop does:
/// none of its other calls are answered meanwhile.
pub(crate) fn block(ms: &AtomicU64) {
    std::thread::sleep(Duration::from_millis(ms.load(Ordering::SeqCst)));
}

#[interface(name = "org.gtk.Menus")]
impl Menus {
    fn start(&self, groups: Vec<u32>) -> Vec<Menu> {
        self.log.lock().unwrap().push(format!("Start {groups:?}"));
        if self.starts.fetch_add(1, Ordering::SeqCst) + 1 >= self.block_from.load(Ordering::SeqCst) {
            block(&self.block_ms);
        }
        let mut subscribed = self.subscribed.lock().unwrap();
        groups.iter().for_each(|g| *subscribed.entry(*g).or_default() += 1);
        self.menus.lock().unwrap().iter().filter(|(g, _, _)| groups.contains(g)).cloned().collect()
    }

    /// Logged so the tests can match every Start with an End: a Start
    /// that snake gave up on must still be ended (S1-9, S1-12).
    fn end(&self, groups: Vec<u32>) {
        self.log.lock().unwrap().push(format!("End {groups:?}"));
        let mut subscribed = self.subscribed.lock().unwrap();
        groups.iter().for_each(|g| *subscribed.entry(*g).or_default() -= 1);
        if let Some(menus) = self.fill_at_end.lock().unwrap().take() {
            *self.menus.lock().unwrap() = menus;
        }
    }
}

/// One action: enabled, and its boolean state if it is stateful.
pub type ActionState = Arc<Mutex<HashMap<String, (bool, Option<bool>)>>>;

struct Actions {
    scope: &'static str,
    actions: ActionState,
    log: Log,
    delay_ms: Arc<AtomicU64>,
}

#[interface(name = "org.gtk.Actions")]
impl Actions {
    /// Answers after the app's delay, without blocking its other calls.
    async fn describe_all(&self) -> HashMap<String, (bool, Signature, Vec<OwnedValue>)> {
        self.log.lock().unwrap().push(format!("DescribeAll {}", self.scope));
        let delay = self.delay_ms.load(Ordering::SeqCst);
        if delay > 0 {
            async_io::Timer::after(Duration::from_millis(delay)).await;
        }
        let actions = self.actions.lock().unwrap();
        actions
            .iter()
            .filter_map(|(name, (enabled, state))| {
                let local = name.strip_prefix(self.scope)?.strip_prefix('.')?;
                let state = state.map(|b| vec![ov(b)]).unwrap_or_default();
                Some((local.to_string(), (*enabled, Signature::Unit, state)))
            })
            .collect()
    }

    fn activate(&self, name: String, _parameter: Vec<OwnedValue>, _platform: HashMap<String, OwnedValue>) {
        self.log.lock().unwrap().push(format!("Activate {}.{}", self.scope, name));
    }
}

/// A GMenuModel app; its connection serves the menu and both action groups.
pub struct GMenuApp {
    pub conn: Connection,
    pub log: Log,
    pub actions: ActionState,
    menus: Shared,
    subscribed: Subscribed,
    delay_ms: Arc<AtomicU64>,
    block_ms: Arc<AtomicU64>,
    block_from: Arc<AtomicU64>,
    fill_at_end: Arc<Mutex<Option<Vec<Menu>>>>,
}

impl GMenuApp {
    pub fn new(address: &str, menus: Vec<Menu>, actions: &[(&str, bool, Option<bool>)]) -> Self {
        let log: Log = Arc::default();
        let state: ActionState = Arc::new(Mutex::new(
            actions.iter().map(|(n, e, s)| (n.to_string(), (*e, *s))).collect(),
        ));
        let delay_ms: Arc<AtomicU64> = Arc::default();
        let block_ms: Arc<AtomicU64> = Arc::default();
        let group = |scope| Actions { scope, actions: state.clone(), log: log.clone(), delay_ms: delay_ms.clone() };
        let (menus, subscribed): (Shared, Subscribed) = (Arc::new(Mutex::new(menus)), Arc::default());
        let served = Menus { menus: menus.clone(), subscribed: subscribed.clone(), log: log.clone(), block_ms: block_ms.clone(), ..Menus::default() };
        let (block_from, fill_at_end) = (served.block_from.clone(), served.fill_at_end.clone());
        let conn = connection::Builder::address(address)
            .unwrap()
            .serve_at(MENUBAR, served)
            .unwrap()
            .serve_at(APP_PATH, group("app"))
            .unwrap()
            .serve_at(WIN_PATH, group("win"))
            .unwrap()
            .build()
            .unwrap();
        GMenuApp { conn, log, actions: state, menus, subscribed, delay_ms, block_ms, block_from, fill_at_end }
    }

    /// Replaces the menus, as an app (or the gtk4-menus module) refilling
    /// its menubar does. As GLib's exporter, it emits org.gtk.Menus.Changed
    /// for group 0 only while someone subscribes to it; returns whether it
    /// did.
    pub fn set_menus(&self, menus: Vec<Menu>) -> bool {
        self.set_group(0, menus)
    }

    /// Replaces the menus, changing menu 0 of `group` in place (an app
    /// filling a menu it already linked): Changed for that group, only
    /// while someone subscribes to it; returns whether it was sent.
    pub fn set_group(&self, group: u32, menus: Vec<Menu>) -> bool {
        let of = |menus: &[Menu]| menus.iter().find(|(g, m, _)| (*g, *m) == (group, 0)).map(|(_, _, i)| i.clone()).unwrap_or_default();
        let removed = of(&self.menus.lock().unwrap()).len() as u32;
        let added = of(&menus);
        *self.menus.lock().unwrap() = menus;
        if self.subscriptions(group) <= 0 {
            return false;
        }
        self.emit_menus_changed(MENUBAR, vec![(group, 0, 0, removed, added)]);
        true
    }

    /// Emits org.gtk.Menus.Changed on `path` with `changes`, whoever
    /// subscribes (the signal is a broadcast).
    pub fn emit_menus_changed(&self, path: &str, changes: Vec<(u32, u32, u32, u32, Vec<Entry>)>) {
        self.conn.emit_signal(None::<&str>, path, "org.gtk.Menus", "Changed", &(changes,)).unwrap();
    }

    /// Once the next End is answered, `menus` replace the app's, with no
    /// signal: a fill that lands while nobody subscribes, as between
    /// snake's read on focus and its fill watch's Start.
    pub fn fill_after_next_end(&self, menus: Vec<Menu>) {
        *self.fill_at_end.lock().unwrap() = Some(menus);
    }

    /// How many subscriptions group `group` has now (Start minus End).
    pub fn subscriptions(&self, group: u32) -> i64 {
        self.subscribed.lock().unwrap().get(&group).copied().unwrap_or(0)
    }

    /// From now on, Start blocks the whole app for `ms` (S1-9).
    pub fn set_start_block(&self, ms: u64) {
        self.set_start_block_from(0, ms);
    }

    /// Start blocks the whole app for `ms` from the `nth` Start (1-based)
    /// the app answers.
    pub fn set_start_block_from(&self, nth: u64, ms: u64) {
        self.block_from.store(nth, Ordering::SeqCst);
        self.block_ms.store(ms, Ordering::SeqCst);
    }

    /// From now on, DescribeAll answers `ms` late (the app's other calls
    /// are answered meanwhile).
    pub fn set_describe_delay(&self, ms: u64) {
        self.delay_ms.store(ms, Ordering::SeqCst);
    }

    pub fn unique_name(&self) -> String {
        self.conn.unique_name().unwrap().to_string()
    }

    pub fn set_enabled(&self, action: &str, enabled: bool) {
        self.actions.lock().unwrap().get_mut(action).unwrap().0 = enabled;
    }

    /// Emits org.gtk.Actions.Changed on `path`, as GTK does when an
    /// action's enabled state or value changes.
    pub fn emit_actions_changed(&self, path: &str) {
        let body = (
            Vec::<String>::new(),
            HashMap::<String, bool>::new(),
            HashMap::<String, OwnedValue>::new(),
            HashMap::<String, (bool, Signature, Vec<OwnedValue>)>::new(),
        );
        self.conn.emit_signal(None::<&str>, path, "org.gtk.Actions", "Changed", &body).unwrap();
    }
}
