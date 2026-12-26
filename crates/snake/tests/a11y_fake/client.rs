//! Calls into snake as the extension makes them, and helpers for their
//! JSON replies.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value as Json;
use zbus::blocking::Connection;

use crate::bus_support::SNAKE;

const PATH: &str = "/com/escapefromny/snake";
const IFACE: &str = "com.escapefromny.snake";

pub fn call(c: &Connection, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> String {
    let reply = c.call_method(Some(SNAKE), PATH, Some(IFACE), method, body).unwrap_or_else(|e| panic!("{method}: {e}"));
    reply.body().deserialize::<String>().unwrap()
}

/// The ids of a menu's items ("" for items without one).
pub fn ids(items: &[Json]) -> Vec<String> {
    items.iter().map(|i| i["id"].as_str().unwrap_or_default().to_string()).collect()
}

/// The item labelled `label`.
pub fn entry<'a>(items: &'a [Json], label: &str) -> &'a Json {
    items.iter().find(|i| i["label"] == label).unwrap_or_else(|| panic!("no {label} in {items:?}"))
}

/// How many messages `rx` gets within `d`.
pub fn count(rx: &mpsc::Receiver<()>, d: Duration) -> usize {
    let deadline = Instant::now() + d;
    let mut n = 0;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if rx.recv_timeout(left).is_ok() {
            n += 1;
        }
    }
    n
}

impl super::World {
    /// FocusChanged for window `window_id` of `app_id` as `focus` does, but
    /// with `pid` (one AT-SPI has no app for: the window is not mapped, and
    /// its reads fail).
    pub fn focus_pid(&self, app_id: &str, window_id: u32, pid: u32) -> Json {
        let title = self.frame(window_id).title.clone();
        let body = (app_id, title.as_str(), window_id, pid, "", "", "", "", "");
        serde_json::from_str(&call(&self.client, "FocusChanged", &body)).unwrap()
    }

    /// FocusChanged for window `window_id` of `app_id`, as `focus` does,
    /// with the menubar `bus_name` exports at `menubar_path`.
    pub fn focus_exported(&self, app_id: &str, window_id: u32, bus_name: &str, menubar_path: &str) -> Json {
        let title = self.frame(window_id).title.clone();
        let body = (app_id, title.as_str(), window_id, std::process::id(), bus_name, menubar_path, "", "", "");
        serde_json::from_str(&call(&self.client, "FocusChanged", &body)).unwrap()
    }

    /// FocusChanged for window `window_id` of `app_id`, then, as the
    /// extension does on MenusChanged, the refetch: one MenusChanged must
    /// reach `changed` within `limit`. The first reply and the refetch's.
    pub fn focus_and_refetch(&self, changed: &mpsc::Receiver<()>, app_id: &str, window_id: u32, limit: Duration) -> (Json, Json) {
        let first = self.focus(app_id, window_id);
        if changed.recv_timeout(limit).is_err() {
            panic!("no MenusChanged within {limit:?} after the focus\n{}", self.log());
        }
        (first, self.focus(app_id, window_id))
    }

    /// How many times snake's log has `line` so far.
    pub fn logged(&self, line: &str) -> usize {
        self.log().matches(line).count()
    }
}
