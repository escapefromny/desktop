//! A fake app that exports org.gtk.Actions on its app and window paths and
//! no menu, as most GTK apps do: actions with parameter types and states of
//! any type, changed by the test while snake runs. It can be made slow:
//! DescribeAll then blocks the app, as a busy main loop does.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::blocking::{connection, Connection};
use zbus::interface;
use zbus::zvariant::{OwnedValue, Signature};

use super::{Log, APP_PATH, WIN_PATH};

/// One action: enabled, parameter type ("" for none), state.
#[derive(Clone, Debug)]
pub struct Action {
    pub enabled: bool,
    pub param: &'static str,
    pub state: Option<OwnedValue>,
}

pub fn action(enabled: bool, param: &'static str, state: Option<OwnedValue>) -> Action {
    Action { enabled, param, state }
}

pub type Table = Arc<Mutex<HashMap<String, Action>>>;

pub(super) struct Group {
    pub(super) scope: &'static str,
    pub(super) actions: Table,
    pub(super) log: Log,
    pub(super) delay_ms: Arc<AtomicU64>,
}

#[interface(name = "org.gtk.Actions")]
impl Group {
    fn describe_all(&self) -> HashMap<String, (bool, Signature, Vec<OwnedValue>)> {
        self.log.lock().unwrap().push(format!("DescribeAll {}", self.scope));
        std::thread::sleep(Duration::from_millis(self.delay_ms.load(Ordering::SeqCst)));
        let actions = self.actions.lock().unwrap();
        actions
            .iter()
            .filter_map(|(name, a)| {
                let local = name.strip_prefix(self.scope)?.strip_prefix('.')?;
                let sig = Signature::try_from(a.param).unwrap();
                let state = a.state.iter().map(|s| s.try_clone().unwrap()).collect();
                Some((local.to_string(), (a.enabled, sig, state)))
            })
            .collect()
    }

    /// Logged as `Activate <scope>.<name> [<param>, ...] {<platform keys>}`,
    /// each parameter as `<signature>:<value>`.
    fn activate(&self, name: String, parameter: Vec<OwnedValue>, platform: HashMap<String, OwnedValue>) {
        let params: Vec<String> = parameter.iter().map(|v| format!("{}:{}", v.value_signature(), **v)).collect();
        let mut keys: Vec<&String> = platform.keys().collect();
        keys.sort();
        self.log.lock().unwrap().push(format!("Activate {}.{} {:?} {:?}", self.scope, name, params, keys));
    }
}

/// The app; its connection serves both action groups.
pub struct ActionsApp {
    pub conn: Connection,
    pub log: Log,
    pub actions: Table,
    delay_ms: Arc<AtomicU64>,
}

impl ActionsApp {
    pub fn new(address: &str, actions: Vec<(&str, Action)>) -> Self {
        let log: Log = Arc::default();
        let table: Table = Arc::new(Mutex::new(actions.into_iter().map(|(n, a)| (n.to_string(), a)).collect()));
        let delay_ms: Arc<AtomicU64> = Arc::default();
        let group = |scope| Group { scope, actions: table.clone(), log: log.clone(), delay_ms: delay_ms.clone() };
        let conn = connection::Builder::address(address)
            .unwrap()
            .serve_at(APP_PATH, group("app"))
            .unwrap()
            .serve_at(WIN_PATH, group("win"))
            .unwrap()
            .build()
            .unwrap();
        ActionsApp { conn, log, actions: table, delay_ms }
    }

    /// From now on, each DescribeAll blocks the app for `ms` first.
    pub fn set_delay(&self, ms: u64) {
        self.delay_ms.store(ms, Ordering::SeqCst);
    }

    pub fn unique_name(&self) -> String {
        self.conn.unique_name().unwrap().to_string()
    }

    pub fn set_enabled(&self, name: &str, enabled: bool) {
        self.actions.lock().unwrap().get_mut(name).unwrap().enabled = enabled;
    }

    pub fn set_state(&self, name: &str, state: OwnedValue) {
        self.actions.lock().unwrap().get_mut(name).unwrap().state = Some(state);
    }

    /// The log lines that start with `prefix`.
    pub fn logged(&self, prefix: &str) -> Vec<String> {
        self.log.lock().unwrap().iter().filter(|l| l.starts_with(prefix)).cloned().collect()
    }
}
