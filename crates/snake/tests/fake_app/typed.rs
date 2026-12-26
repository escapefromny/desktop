//! A GMenuModel app whose actions have parameter types and states of any
//! type (`actions::Action`), as real GTK apps export them: Calculator's
//! `win.mode` radios take a string and hold the current mode as their
//! state. Activate logs its parameters as `actions` does.
//!
//! `with_menubar_actions` also serves org.gtk.Actions on the menubar path,
//! as `unity`, so a test can see any action call that reaches the menus
//! object path.

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use zbus::blocking::{connection, Connection};

use super::actions::{Action, Group, Table};
use super::{Log, Menu, Menus, APP_PATH, MENUBAR, WIN_PATH};

/// The app; its connection serves the menu and both action groups.
pub struct TypedGMenuApp {
    pub conn: Connection,
    pub log: Log,
    pub actions: Table,
}

impl TypedGMenuApp {
    pub fn new(address: &str, menus: Vec<Menu>, actions: Vec<(&str, Action)>) -> Self {
        Self::build(address, menus, actions, false)
    }

    /// The app, with an action group on its menubar path too: its `unity.*`
    /// actions, logged as `DescribeAll unity` and `Activate unity.<name>`.
    pub fn with_menubar_actions(address: &str, menus: Vec<Menu>, actions: Vec<(&str, Action)>) -> Self {
        Self::build(address, menus, actions, true)
    }

    fn build(address: &str, menus: Vec<Menu>, actions: Vec<(&str, Action)>, menubar_actions: bool) -> Self {
        let log: Log = Arc::default();
        let table: Table = Arc::new(Mutex::new(actions.into_iter().map(|(n, a)| (n.to_string(), a)).collect()));
        let delay_ms: Arc<AtomicU64> = Arc::default();
        let group = |scope| Group { scope, actions: table.clone(), log: log.clone(), delay_ms: delay_ms.clone() };
        let mut builder = connection::Builder::address(address)
            .unwrap()
            .serve_at(MENUBAR, Menus { menus: Arc::new(Mutex::new(menus)), log: log.clone(), ..Menus::default() })
            .unwrap()
            .serve_at(APP_PATH, group("app"))
            .unwrap()
            .serve_at(WIN_PATH, group("win"))
            .unwrap();
        if menubar_actions {
            builder = builder.serve_at(MENUBAR, group("unity")).unwrap();
        }
        let conn = builder.build().unwrap();
        TypedGMenuApp { conn, log, actions: table }
    }

    pub fn unique_name(&self) -> String {
        self.conn.unique_name().unwrap().to_string()
    }

    pub fn set_state(&self, name: &str, state: zbus::zvariant::OwnedValue) {
        self.actions.lock().unwrap().get_mut(name).unwrap().state = Some(state);
    }

    /// The log lines that start with `prefix`.
    pub fn logged(&self, prefix: &str) -> Vec<String> {
        self.log.lock().unwrap().iter().filter(|l| l.starts_with(prefix)).cloned().collect()
    }
}
