//! The extension's side of the conversation with snake, for the bus tests.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value as Json;
use zbus::blocking::{Connection, MessageIterator};
use zbus::MatchRule;

use super::Log;

const PATH: &str = "/com/escapefromny/snake";
const IFACE: &str = "com.escapefromny.snake";

pub struct Client {
    pub conn: Connection,
}

/// What FocusChanged gets from a window.
#[derive(Default)]
pub struct Window<'a> {
    pub app_id: &'a str,
    pub window_id: u32,
    pub bus_name: &'a str,
    pub menubar_path: &'a str,
    pub app_actions_path: &'a str,
    pub win_actions_path: &'a str,
}

impl Client {
    fn call(&self, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> String {
        let reply = self
            .conn
            .call_method(Some("com.escapefromny.snake"), PATH, Some(IFACE), method, body)
            .unwrap_or_else(|e| panic!("{method}: {e}"));
        reply.body().deserialize::<String>().unwrap()
    }

    pub fn focus(&self, w: &Window) -> Json {
        let body = (
            w.app_id, "Title", w.window_id, 0u32, w.bus_name, w.menubar_path, "",
            w.app_actions_path, w.win_actions_path,
        );
        serde_json::from_str(&self.call("FocusChanged", &body)).unwrap()
    }

    pub fn open(&self, submenu_id: &str) -> Vec<Json> {
        let json: Json = serde_json::from_str(&self.call("OpenSubmenu", &(submenu_id,))).unwrap();
        json["items"].as_array().unwrap().clone()
    }

    pub fn activate(&self, id: &str, action: &str) {
        self.conn
            .call_method(Some("com.escapefromny.snake"), PATH, Some(IFACE), "ActivateItem", &(id, action))
            .unwrap();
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
        let iter = MessageIterator::for_match_rule(rule, &self.conn, None).unwrap();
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
}

/// The top-level ids of a FocusChanged reply.
pub fn top_ids(focus: &Json) -> Vec<String> {
    focus["items"].as_array().unwrap().iter().map(|i| i["submenu_id"].as_str().unwrap().to_string()).collect()
}

pub fn top_labels(focus: &Json) -> Vec<String> {
    focus["items"].as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap().to_string()).collect()
}

/// A menu as labels, "—" for separators and "[name]" for builtins.
pub fn labels(items: &[Json]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i["type"].as_str().unwrap() {
            "separator" => "—".to_string(),
            "builtin" => format!("[{}]", i["builtin"].as_str().unwrap()),
            _ => i["label"].as_str().unwrap().to_string(),
        })
        .collect()
}

/// The item labelled `label`.
pub fn entry<'a>(items: &'a [Json], label: &str) -> &'a Json {
    items.iter().find(|i| i["label"] == label).unwrap_or_else(|| panic!("no {label} in {:?}", labels(items)))
}

/// Waits up to 5 s for `log` to hold `line`.
pub fn wait_log(log: &Log, line: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !log.lock().unwrap().iter().any(|l| l == line) {
        assert!(Instant::now() < deadline, "never logged {line:?}: {:?}", log.lock().unwrap());
        std::thread::sleep(Duration::from_millis(10));
    }
}
