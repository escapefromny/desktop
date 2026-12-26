//! Tray menus: dbusmenu, read as the items snake would send for it, and what
//! happens when one is chosen.
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use async_channel::{Receiver, Sender};
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

use crate::bus::{Ask, News};
use crate::log;
use crate::props::{get, text};
use crate::queue::latest;
use crate::wire::{Item, Kind};

const DBUSMENU: &str = "com.canonical.dbusmenu";
/// Starts the id of every submenu that comes from the tray.
pub const PREFIX: &str = "tray:";
/// The action of an item without a menu.
const ACTIVATE: &str = "activate";

/// An item's number, its properties and its children.
type Layout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

/// A submenu of the menu at `path` of the app at `name`.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    name: String,
    path: String,
    parent: i32,
}

impl Place {
    fn id(&self) -> String {
        format!("{PREFIX}{} {} {}", self.name, self.path, self.parent)
    }

    fn parse(id: &str) -> Option<Place> {
        let mut parts = id.strip_prefix(PREFIX)?.split(' ');
        let place = Place { name: parts.next()?.into(), path: parts.next()?.into(), parent: parts.next()?.parse().ok()? };
        parts.next().is_none().then_some(place)
    }
}

/// The submenu id of the whole menu at `path` of `name`.
pub fn root(name: &str, path: &str) -> String {
    Place { name: name.into(), path: path.into(), parent: 0 }.id()
}

/// What stands for the menu of an item that has none, called `title`.
pub fn open_item(name: &str, path: &str, title: &str) -> (String, Item) {
    let label = if title.is_empty() { "Open".into() } else { format!("Open {title}") };
    (root(name, path), Item { id: ACTIVATE.into(), label, enabled: true, action: ACTIVATE.into(), ..Item::default() })
}

/// "_File" is File, and "__" an underscore.
fn plain(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '_' { chars.next() } else { Some(c) });
    }
    out
}

/// "[["Control", "Shift", "s"]]" as "Ctrl+Shift+S".
fn shortcut(props: &HashMap<String, OwnedValue>) -> String {
    let Some(keys) = get::<Vec<Vec<String>>>(props, "shortcut").and_then(|all| all.into_iter().next()) else { return String::new() };
    let name = |k: String| match k.as_str() {
        "Control" => "Ctrl".into(),
        _ if k.chars().count() == 1 => k.to_uppercase(),
        _ => k,
    };
    keys.into_iter().map(name).collect::<Vec<_>>().join("+")
}

fn item(place: &Place, (id, props, children): &Layout) -> Option<Item> {
    if get::<bool>(props, "visible") == Some(false) {
        return None;
    }
    let enabled = get::<bool>(props, "enabled").unwrap_or(true);
    if text(props, "type") == "separator" {
        return Some(Item { kind: Kind::Separator, enabled, ..Item::default() });
    }
    let label = plain(&text(props, "label"));
    if label.is_empty() {
        return None;
    }
    let common = Item { id: id.to_string(), label, enabled, ..Item::default() };
    if text(props, "children-display") == "submenu" || !children.is_empty() {
        let submenu_id = Place { parent: *id, ..place.clone() }.id();
        return Some(Item { kind: Kind::Submenu, submenu_id, children: items(place, children), ..common });
    }
    Some(Item {
        action: id.to_string(),
        accel: shortcut(props),
        toggle_type: text(props, "toggle-type"),
        toggle_state: get::<i32>(props, "toggle-state") == Some(1),
        ..common
    })
}

fn items(place: &Place, children: &[OwnedValue]) -> Vec<Item> {
    children.iter().filter_map(|c| item(place, &Layout::try_from(c.try_clone().ok()?).ok()?)).collect()
}

fn event(bus: &Connection, place: &Place, id: i32, what: &str) -> zbus::Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(0));
    bus.call_method(Some(place.name.as_str()), place.path.as_str(), Some(DBUSMENU), "Event", &(id, what, Value::from(0i32), now)).map(drop)
}

fn open(bus: &Connection, id: &str) -> zbus::Result<Vec<Item>> {
    let place = Place::parse(id).ok_or_else(|| zbus::Error::Failure(format!("no such menu: {id}")))?;
    let (name, path) = (Some(place.name.as_str()), place.path.as_str());
    // Many apps fill a menu in only when told that it opens. Not all of them
    // answer that, and the menu may be there all the same.
    let _ = bus.call_method(name, path, Some(DBUSMENU), "AboutToShow", &place.parent);
    let _ = event(bus, &place, place.parent, "opened");
    let every: Vec<&str> = vec![];
    let reply = bus.call_method(name, path, Some(DBUSMENU), "GetLayout", &(place.parent, -1i32, every))?;
    let (_, (_, _, children)): (u32, Layout) = reply.body().deserialize()?;
    Ok(items(&place, &children))
}

fn activate(bus: &Connection, menu: &str, action: &str) -> zbus::Result<()> {
    let place = Place::parse(menu).ok_or_else(|| zbus::Error::Failure(format!("no such menu: {menu}")))?;
    if action == ACTIVATE {
        return bus.call_method(Some(place.name.as_str()), place.path.as_str(), Some(super::ITEM), "Activate", &(0i32, 0i32)).map(drop);
    }
    let id = action.parse().map_err(|_| zbus::Error::Failure(format!("no such item: {action}")))?;
    event(bus, &place, id, "clicked")
}

/// Answers what the bar asks of tray menus, on a thread of its own.
pub fn answer(bus: Connection, asked: Receiver<Ask>, tell: Sender<News>) {
    std::thread::spawn(move || {
        while let Ok(ask) = asked.recv_blocking() {
            // Scrubbing over the icons: only the last one matters.
            match latest(ask, &asked, |a| matches!(a, Ask::Open { .. })) {
                Ask::Open { ticket, id } => {
                    let items = open(&bus, &id).inspect_err(|e| log::line(format_args!("opening a tray menu failed: {e}"))).ok();
                    if tell.send_blocking(News::Items { ticket, items }).is_err() {
                        return;
                    }
                }
                Ask::Activate { menu, action, .. } => {
                    if let Err(e) = activate(&bus, &menu, &action) {
                        log::line(format_args!("running a tray item failed: {e}"));
                    }
                }
                Ask::PowerMode(_) => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_come_back_as_they_went() {
        let id = root(":1.42", "/org/x/Menu");
        assert_eq!(Place::parse(&id), Some(Place { name: ":1.42".into(), path: "/org/x/Menu".into(), parent: 0 }));
        for bad in ["k:file", "tray:", "tray::1.2 /x", "tray::1.2 /x y", "tray::1.2 /x 3 4"] {
            assert_eq!(Place::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn labels_lose_their_mnemonics() {
        assert_eq!(plain("_File"), "File");
        assert_eq!(plain("Save _As"), "Save As");
        assert_eq!(plain("snake__case"), "snake_case");
        assert_eq!(plain("end_"), "end");
    }
}
