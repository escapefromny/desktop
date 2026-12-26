//! What the C1 bus tests share: snake on a private bus, a GMenuModel app
//! whose Tools menu has accelerators, and the extension's client.

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use serde_json::Value as Json;

use crate::bus_support::*;
use crate::fake_app::client::*;
use crate::fake_app::*;

use super::FakeCabbie;

/// The frame menu the app's Tools menu becomes.
pub const TOOLS: &str = "k:other:0";
/// Time for a signal to reach the test.
pub const SETTLE: Duration = Duration::from_millis(1200);
/// OPEN_WAIT (100 ms) plus margin for the rest of an open.
pub const OPEN_BOUND: Duration = Duration::from_millis(350);

/// Fields drop in order: the client, app and cabbie, then snake, then the
/// bus.
pub struct Setup {
    pub c: Client,
    pub changed: Receiver<()>,
    pub app: GMenuApp,
    pub name: String,
    pub cabbie: Option<FakeCabbie>,
    pub snake: Snake,
    pub bus: Bus,
}

/// The table the tests' cabbie maps by default.
pub const TABLE: [(&str, &str); 2] = [
    ("<Primary>j", "Cmd-J"),
    ("<Primary><Shift>j", "Shift-Cmd-J"),
];

/// snake with no cabbie on the bus.
pub fn setup(tag: &str) -> Setup {
    setup_with(Bus::new(tag), |_| None)
}

/// snake with a cabbie mapping `TABLE` at generation 1.
pub fn with_cabbie(tag: &str) -> Setup {
    setup_with(Bus::new(tag), |a| Some(FakeCabbie::new(a, &TABLE, Some(1))))
}

/// snake started after `cabbie` (made on the bus's address), so no owner
/// change is seen at the start.
pub fn setup_with(bus: Bus, cabbie: impl FnOnce(&str) -> Option<FakeCabbie>) -> Setup {
    let cabbie = cabbie(&bus.address);
    let snake = bus.snake_logged(&[]);
    bus.wait_owned(SNAKE);
    let tools = vec![
        with_accel(item("Frob", "app.frob"), "<Primary>j"),
        with_accel(item("Undo Frob", "app.unfrob"), "<Primary><Shift>j"),
        item("Plain", "app.plain"),
    ];
    let menus = vec![(0, 0, vec![submenu("_Tools", 1, 0)]), (1, 0, tools)];
    let actions = [
        ("app.frob", true, None),
        ("app.unfrob", true, None),
        ("app.plain", true, None),
    ];
    let app = GMenuApp::new(&bus.address, menus, &actions);
    let c = Client {
        conn: bus.connect(),
    };
    let changed = c.menus_changed();
    let name = app.unique_name();
    let s = Setup {
        c,
        changed,
        app,
        name,
        cabbie,
        snake,
        bus,
    };
    wait_out(&s.bus, "[chords] watching cabbie", 1);
    s
}

pub fn window(name: &str) -> Window<'_> {
    Window {
        app_id: "org.example.Chords",
        bus_name: name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    }
}

impl Setup {
    /// Focuses the app; checks the reply is quick and has its menus.
    pub fn focus(&self) -> Duration {
        let start = Instant::now();
        let reply = self.c.focus(&window(&self.name));
        let took = start.elapsed();
        assert_eq!(top_labels(&reply)[4], "Tools", "{reply}");
        took
    }

    /// Opens Tools; checks the open is within its bound.
    pub fn open_tools(&self) -> Vec<Json> {
        let start = Instant::now();
        let items = self.c.open(TOOLS);
        let took = start.elapsed();
        assert!(took < OPEN_BOUND, "OpenSubmenu took {took:?}");
        items
    }

    pub fn cabbie(&self) -> &FakeCabbie {
        self.cabbie.as_ref().expect("a cabbie")
    }
}

/// Waits up to 5 s for snake's log to hold `line` `n` times.
pub fn wait_out(bus: &Bus, line: &str, n: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while bus.snake_out().matches(line).count() < n {
        assert!(
            Instant::now() < deadline,
            "snake never logged {line:?} {n} times:\n{}",
            bus.snake_out()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// (accel, accel_display) of the item labelled `label`.
pub fn shown(items: &[Json], label: &str) -> (String, Option<String>) {
    let e = entry(items, label);
    (
        e["accel"].as_str().unwrap_or("").to_string(),
        e.get("accel_display")
            .and_then(|d| d.as_str())
            .map(String::from),
    )
}

pub fn raw(items: &[Json]) {
    assert_eq!(
        shown(items, "Frob"),
        ("<Primary>j".into(), None),
        "{items:?}"
    );
    assert_eq!(
        shown(items, "Undo Frob"),
        ("<Primary><Shift>j".into(), None),
        "{items:?}"
    );
    assert!(
        items.iter().all(|i| i.get("accel_display").is_none()),
        "{items:?}"
    );
}

/// How many MenusChanged arrive within `d`.
pub fn count(changed: &Receiver<()>, d: Duration) -> usize {
    let deadline = Instant::now() + d;
    let mut n = 0;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if changed.recv_timeout(left).is_ok() {
            n += 1;
        }
    }
    n
}

/// Opens Tools until `ok` holds of it, up to 5 s.
pub fn open_until(s: &Setup, ok: impl Fn(&[Json]) -> bool) -> Vec<Json> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let items = s.c.open(TOOLS);
        if ok(&items) {
            return items;
        }
        assert!(
            Instant::now() < deadline,
            "Tools never became as expected: {items:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
