//! The slow-app rig of atspi_slow_app.rs: two fake AT-SPI apps (zbus
//! objects in this process) on a private a11y bus (a dbus-daemon), found
//! through a fake org.a11y.Bus on a private session bus, whose GetAddress
//! answers after a set delay. Only dbus-daemons are started (scrubbed,
//! private, nothing bus-activatable).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::atspi::WindowInfo;
use crate::atspi_support::{Display, Harness};
use zbus::blocking::{connection, Connection};
use zbus::zvariant::OwnedObjectPath;

pub const ROOT: &str = "/org/a11y/atspi/accessible/root";
/// How long the slow app sleeps in GetActions: past the 250 ms deadline.
pub const HANG: Duration = Duration::from_millis(700);
/// How long the first GetAddress takes (an a11y bus launched on demand):
/// past the 250 ms read deadline, within the 1 s connect timeout (A1-14).
pub const SLOW_LAUNCH: Duration = Duration::from_millis(400);

#[derive(Clone, Default)]
pub struct FakeA11yBus {
    address: Arc<Mutex<String>>,
    pub calls: Arc<AtomicUsize>,
    pub delay: Arc<Mutex<Duration>>,
}

#[zbus::interface(name = "org.a11y.Bus")]
impl FakeA11yBus {
    /// Answers after `delay` (a timer: the fake's other calls go on).
    async fn get_address(&self) -> String {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let delay = *self.delay.lock().unwrap();
        async_io::Timer::after(delay).await;
        self.address.lock().unwrap().clone()
    }
}

/// An app root (`frame: None`) or its frame.
struct Node {
    title: Option<String>,
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Node {
    fn get_children(
        &self,
        #[zbus(connection)] c: &zbus::Connection,
    ) -> Vec<(String, OwnedObjectPath)> {
        match self.title {
            None => vec![(
                c.unique_name().unwrap().to_string(),
                OwnedObjectPath::try_from("/f").unwrap(),
            )],
            Some(_) => vec![],
        }
    }
    fn get_role(&self) -> u32 {
        if self.title.is_some() {
            23
        } else {
            75
        }
    }
    fn get_interfaces(&self) -> Vec<String> {
        vec![
            "org.a11y.atspi.Accessible".into(),
            "org.a11y.atspi.Action".into(),
        ]
    }
    fn get_state(&self) -> Vec<u32> {
        vec![0, 0]
    }
    #[zbus(property)]
    fn name(&self) -> String {
        self.title.clone().unwrap_or_default()
    }
}

struct Actions {
    name: String,
    slow: Arc<AtomicBool>,
}

#[zbus::interface(name = "org.a11y.atspi.Action")]
impl Actions {
    fn get_actions(&self) -> Vec<(String, String, String)> {
        if self.slow.load(Ordering::SeqCst) {
            std::thread::sleep(HANG);
        }
        vec![(self.name.clone(), String::new(), String::new())]
    }
    fn do_action(&self, _index: i32) -> bool {
        true
    }
}

fn app(address: &str, title: &str, action: &str, slow: Arc<AtomicBool>) -> Connection {
    connection::Builder::address(address)
        .unwrap()
        .serve_at(ROOT, Node { title: None })
        .unwrap()
        .serve_at(
            "/f",
            Node {
                title: Some(title.into()),
            },
        )
        .unwrap()
        .serve_at(
            "/f",
            Actions {
                name: action.into(),
                slow,
            },
        )
        .unwrap()
        .build()
        .unwrap()
}

struct Registry {
    apps: Vec<String>,
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Registry {
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        self.apps
            .iter()
            .map(|a| (a.clone(), OwnedObjectPath::try_from(ROOT).unwrap()))
            .collect()
    }
}

/// The private buses, the two apps ("Slow" and "Fast", in this process,
/// pid ours) and the fake org.a11y.Bus whose GetAddress takes
/// `SLOW_LAUNCH`.
pub struct Rig {
    pub h: Harness,
    pub fake: FakeA11yBus,
    pub slow: Arc<AtomicBool>,
    _conns: Vec<Connection>,
}

pub fn rig() -> Option<Rig> {
    rig_with(SLOW_LAUNCH)
}

/// The rig with GetAddress answering after `launch`.
pub fn rig_with(launch: Duration) -> Option<Rig> {
    let mut h = Harness::start_with(Display::None, false)?;
    let a11y = h.start_bus("session", "a1");
    let slow = Arc::new(AtomicBool::new(false));
    let slow_app = app(&a11y, "Slow", "a.x", slow.clone());
    let fast_app = app(&a11y, "Fast", "b.y", Arc::new(AtomicBool::new(false)));
    let apps = [&slow_app, &fast_app].map(|c| c.unique_name().unwrap().to_string());
    let registry = connection::Builder::address(a11y.as_str())
        .unwrap()
        .name("org.a11y.atspi.Registry")
        .unwrap()
        .serve_at(
            ROOT,
            Registry {
                apps: apps.to_vec(),
            },
        )
        .unwrap()
        .build()
        .unwrap();
    let fake = FakeA11yBus::default();
    *fake.address.lock().unwrap() = a11y.clone();
    *fake.delay.lock().unwrap() = launch;
    let a11y_bus = connection::Builder::address(h.session_address.as_str())
        .unwrap()
        .name("org.a11y.Bus")
        .unwrap()
        .serve_at("/org/a11y/bus", fake.clone())
        .unwrap()
        .build()
        .unwrap();
    Some(Rig {
        h,
        fake,
        slow,
        _conns: vec![slow_app, fast_app, registry, a11y_bus],
    })
}

impl Rig {
    pub async fn session(&self) -> zbus::Connection {
        zbus::connection::Builder::address(self.h.session_address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap()
    }

    /// Drops the apps and the fake bus first, then tears the buses down.
    pub fn shutdown(self) {
        drop(self._conns);
        self.h.shutdown().unwrap();
    }
}

pub fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

pub fn win(title: &str) -> WindowInfo {
    WindowInfo {
        window_id: if title == "Slow" { 1 } else { 2 },
        pid: std::process::id(),
        app_id: String::new(),
        title: title.into(),
    }
}
