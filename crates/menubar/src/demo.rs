//! `--demo`: a made-up app with one of every kind of item, in place of snake.
//! It answers the same questions with the same types, so the bar cannot tell.
mod bluetooth;
mod net;
mod sound;
mod tray;

pub use bluetooth::bluetooth;
pub use net::net;
pub use sound::sound;
pub use tray::tray;

use std::collections::BTreeSet;
use std::time::Duration;

use async_channel::{Receiver, Sender};

use crate::bus::{Ask, News};
use crate::focus::Shown;
use crate::log;
use crate::power::{Battery, Modes, Power, State};
use crate::wire::{Item, Kind, Reply, APP_MENU};

/// How long the slow submenu takes.
const SLOW: Duration = Duration::from_millis(800);
const TITLES: [(&str, &str); 8] =
    [(APP_MENU, "Demo"), ("battery", "Battery"), ("checks", "Checks"), ("subs", "Submenus"), ("keys", "Keys"), ("text", "Text"), ("long", "Long"), ("net", "Network")];

const fn battery(percent: u8, state: State, left: i64) -> Option<Battery> {
    Some(Battery { percent, state, left })
}

const BATTERIES: [(&str, Option<Battery>); 7] = [
    ("62%, on Battery", battery(62, State::Discharging, 9665)),
    ("15%, on Battery", battery(15, State::Discharging, 2100)),
    ("1%, on Battery", battery(1, State::Discharging, 0)),
    ("40%, Charging", battery(40, State::Charging, 4500)),
    ("80%, Held There", battery(80, State::Held, 0)),
    ("100%, Full", battery(100, State::Full, 0)),
    ("No Battery", None),
];

/// What is on, and what was chosen last.
#[derive(Debug)]
pub struct Demo {
    on: BTreeSet<String>,
    size: String,
    battery: String,
    /// An index into `net::CASES`.
    net: usize,
    mode: String,
    last: String,
}

fn item(label: &str) -> Item {
    Item { id: label.into(), label: label.into(), enabled: true, action: "choose".into(), ..Item::default() }
}

fn dim(item: Item) -> Item {
    Item { enabled: false, ..item }
}

/// `chord` as cabbie would give it.
fn key(label: &str, chord: &str) -> Item {
    Item { accel_display: chord.into(), ..item(label) }
}

/// `accel` as GTK writes it, for when there is no cabbie.
fn plain_key(label: &str, accel: &str) -> Item {
    Item { accel: accel.into(), ..item(label) }
}

fn rule() -> Item {
    Item { kind: Kind::Separator, enabled: true, ..Item::default() }
}

fn builtin(name: &str, label: &str) -> Item {
    Item { kind: Kind::Builtin, builtin: name.into(), ..Item { action: String::new(), ..item(label) } }
}

/// A submenu that comes with its items.
fn sub(label: &str, children: Vec<Item>) -> Item {
    Item { kind: Kind::Submenu, children, action: String::new(), ..item(label) }
}

/// A submenu that has to be asked for.
fn ask(label: &str, id: &str) -> Item {
    Item { submenu_id: id.into(), ..sub(label, vec![]) }
}

impl Default for Demo {
    fn default() -> Demo {
        Demo { on: ["Show Toolbar", "Word Wrap"].map(String::from).into(), size: "Medium".into(), battery: "62%, on Battery".into(), net: 0, mode: "balanced".into(), last: String::new() }
    }
}

impl Demo {
    pub fn bar() -> Reply {
        Reply { app_name: "Demo".into(), items: TITLES.iter().map(|(id, label)| ask(label, id)).collect() }
    }

    fn check(&self, label: &str) -> Item {
        Item { toggle_type: "checkmark".into(), toggle_state: self.on.contains(label), action: "toggle".into(), ..item(label) }
    }

    fn radio(&self, label: &str) -> Item {
        Item { toggle_type: "radio".into(), toggle_state: self.size == label, action: "size".into(), ..item(label) }
    }

    /// The batteries to pretend to have.
    pub fn power(&self) -> Power {
        let battery = BATTERIES.iter().find(|b| b.0 == self.battery).and_then(|b| b.1);
        let modes = Modes { all: ["power-saver", "balanced", "performance"].map(String::from).into(), now: self.mode.clone() };
        Power { battery, others: vec![("MX Master 3S".into(), 80), ("Headphones".into(), 45)], modes }
    }

    pub fn menu(&self, id: &str) -> Vec<Item> {
        match id {
            APP_MENU => vec![
                item("About Demo"),
                dim(item(&if self.last.is_empty() { "Nothing Chosen Yet".into() } else { format!("Last Chosen: {}", self.last) })),
                rule(),
                key("Preferences…", "⌘,"),
                rule(),
                builtin("hide-app", "Hide Demo"),
                builtin("quit-app", "Quit Demo"),
            ],
            "battery" => BATTERIES.iter().map(|(label, _)| Item {
                toggle_type: "radio".into(), toggle_state: self.battery == *label, action: "battery".into(), ..item(label)
            }).collect(),
            "net" => net::CASES.iter().enumerate().map(|(i, (label, ..))| Item {
                toggle_type: "radio".into(), toggle_state: self.net == i, action: "net".into(), ..item(label)
            }).collect(),
            "checks" => vec![
                self.check("Show Toolbar"),
                self.check("Show Sidebar"),
                Item { accel_display: "⌥⌘W".into(), ..self.check("Word Wrap") },
                rule(),
                self.radio("Small"),
                self.radio("Medium"),
                self.radio("Large"),
                rule(),
                dim(Item { toggle_state: true, ..self.check("Checked, but Off Limits") }),
                item("Not a Checkbox"),
            ],
            "subs" => vec![
                sub("Open Recent", vec![item("notes.txt"), item("plan.md"), item("skull.svg"), rule(), item("Clear Menu")]),
                sub("Three Deep", vec![sub("Two", vec![sub("Three", vec![item("The Bottom"), item("Also the Bottom")]), item("Beside Three")]), item("Beside Two")]),
                sub("View Options", vec![self.check("Show Toolbar"), self.check("Show Sidebar"), rule(), self.radio("Small"), self.radio("Medium"), self.radio("Large")]),
                rule(),
                ask("Asked For", "quick"),
                ask("Asked For, Slowly", "slow"),
                ask("Empty", "empty"),
                dim(sub("Off Limits", vec![item("Never Seen")])),
                rule(),
                item("A Plain Item"),
            ],
            "tray" => vec![
                item("Open Window"),
                sub("Status", vec![self.radio("Small"), self.radio("Medium"), self.radio("Large")]),
                rule(),
                item("Quit from the Tray"),
            ],
            "quick" | "slow" => vec![item("It Came"), item("So Did This")],
            "keys" => vec![
                key("New Window", "⌘N"),
                key("Reopen Closed Tab", "⇧⌘T"),
                key("Paste and Match Style", "⌥⇧⌘V"),
                key("Every Modifier", "⌃⌥⇧⌘K"),
                rule(),
                key("Move Left", "⌘←"),
                key("Move Up", "⌘↑"),
                key("Delete", "⌘⌫"),
                key("Return", "⌘↩"),
                key("Refresh", "F5"),
                rule(),
                plain_key("Without cabbie", "<Primary><Shift>n"),
                plain_key("Zoom In", "<Primary>plus"),
                dim(key("Undo", "⌘Z")),
            ],
            "text" => vec![
                item("Short"),
                item("A label that goes on for a good while longer than any sensible person would ever write in a menu, and then some more"),
                key("A long label with a key at its far end, which it must not run into", "⇧⌘L"),
                rule(),
                item("Größe ändern"),
                item("日本語のメニュー"),
                item("Fish & Chips <b>not bold</b>"),
                item("Party 🎉"),
            ],
            "long" => (1..=60).map(|i| if i % 10 == 0 { sub(&format!("Row {i}"), vec![item(&format!("Inside {i}"))]) } else { item(&format!("Row {i}")) }).collect(),
            _ => vec![],
        }
    }

    pub fn choose(&mut self, id: &str, action: &str) {
        match action {
            "toggle" => {
                if !self.on.remove(id) {
                    self.on.insert(id.into());
                }
            }
            "size" => self.size = id.into(),
            "battery" => self.battery = id.into(),
            "net" => self.net = net::CASES.iter().position(|c| c.0 == id).unwrap_or(0),
            _ => {}
        }
        self.last = id.into();
    }
}

pub fn start(power: impl Fn(Power) -> bool + Send + 'static, net: impl Fn(usize) + Send + 'static) -> (Sender<Ask>, Receiver<News>) {
    let (ask, asked) = async_channel::unbounded();
    let (tell, news) = async_channel::unbounded();
    std::thread::spawn(move || {
        let mut demo = Demo::default();
        power(demo.power());
        let mut told = tell.send_blocking(News::Shown(Shown { window: 1, reply: Demo::bar() }));
        while let (Ok(()), Ok(ask)) = (&told, asked.recv_blocking()) {
            match ask {
                Ask::Open { ticket, id } => {
                    if id == "slow" {
                        std::thread::sleep(SLOW);
                    }
                    told = tell.send_blocking(News::Items { ticket, items: Some(demo.menu(&id)) });
                }
                Ask::PowerMode(mode) => {
                    log::line(format_args!("mode {mode}"));
                    demo.mode = mode;
                    power(demo.power());
                }
                Ask::Activate { id, action, .. } => {
                    demo.choose(&id, &action);
                    net(demo.net);
                    power(demo.power());
                    log::line(format_args!("chose {id}"));
                }
            }
        }
    });
    (ask, news)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rows::{rows, Mark, Row};

    fn marks(demo: &Demo) -> Vec<(String, Mark)> {
        rows("checks", "Demo", &demo.menu("checks")).iter().filter_map(|r| match r {
            Row::Item { label, mark, .. } if *mark != Mark::None => Some((label.clone(), *mark)),
            _ => None,
        }).collect()
    }

    #[test]
    fn choosing_changes_what_is_on() {
        let mut demo = Demo::default();
        let on = |l: &str, m| (l.to_string(), m);
        let limits = on("Checked, but Off Limits", Mark::Check);
        assert_eq!(marks(&demo), [on("Show Toolbar", Mark::Check), on("Word Wrap", Mark::Check), on("Medium", Mark::Dot), limits.clone()]);
        demo.choose("Show Toolbar", "toggle");
        demo.choose("Show Sidebar", "toggle");
        demo.choose("Large", "size");
        assert_eq!(marks(&demo), [on("Show Sidebar", Mark::Check), on("Word Wrap", Mark::Check), on("Large", Mark::Dot), limits]);
        assert_eq!(demo.menu(APP_MENU)[1].label, "Last Chosen: Large");
    }

    #[test]
    fn the_battery_changes_with_its_menu() {
        let mut demo = Demo::default();
        assert_eq!(demo.power().battery.unwrap().percent, 62);
        demo.choose("15%, on Battery", "battery");
        assert!(demo.power().battery.unwrap().low());
        demo.choose("No Battery", "battery");
        assert_eq!(demo.power().battery, None);
    }

    #[test]
    fn the_network_changes_with_its_menu() {
        let mut demo = Demo::default();
        demo.choose("Cable and Wi-Fi", "net");
        assert_eq!(demo.net, 1);
        assert!(demo.menu("net")[1].toggle_state);
    }

    #[test]
    fn every_title_has_a_menu() {
        let demo = Demo::default();
        for item in Demo::bar().items {
            assert!(!demo.menu(&item.submenu_id).is_empty(), "{}", item.label);
        }
        assert!(demo.menu("empty").is_empty());
    }
}
