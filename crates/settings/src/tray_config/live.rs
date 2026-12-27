//! Live StatusNotifierWatcher discovery over the session D-Bus.

use std::collections::HashMap;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_IFACE: &str = "org.kde.StatusNotifierItem";
const PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";
const DBUS_TIMEOUT: Duration = Duration::from_secs(2);

/// Live tray icon discovered from `org.kde.StatusNotifierWatcher`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveTrayItem {
    /// Raw entry from `RegisteredStatusNotifierItems` (e.g. `:1.42/StatusNotifierItem`).
    pub service: String,
    /// StatusNotifierItem `Id` property (may be empty).
    pub id: String,
    /// StatusNotifierItem `Title` property (may be empty).
    pub title: String,
}

impl LiveTrayItem {
    /// Best human-readable display label (`title`, falling back to `id`, then `service`).
    pub fn display_name(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.id.is_empty() {
            &self.id
        } else {
            &self.service
        }
    }

    /// Canonical key written into `tray.toml` when toggling this item.
    pub fn config_key(&self) -> &str {
        if !self.id.is_empty() {
            &self.id
        } else if !self.title.is_empty() {
            &self.title
        } else {
            &self.service
        }
    }

    /// Matchable names (`[id, title]`) for case-insensitive matching against `tray.toml`.
    pub fn match_names(&self) -> [&str; 2] {
        [&self.id, &self.title]
    }
}

/// Synchronously queries `org.kde.StatusNotifierWatcher` and fetches each item's `Id` and `Title`.
pub fn discover_live_items() -> Vec<LiveTrayItem> {
    let Ok(builder) = zbus::blocking::connection::Builder::session() else {
        return Vec::new();
    };
    let Ok(bus) = builder.method_timeout(DBUS_TIMEOUT).build() else {
        return Vec::new();
    };
    let Ok(watcher_props) = get_all_props(&bus, WATCHER, WATCHER_PATH, WATCHER) else {
        return Vec::new();
    };
    let services: Vec<String> =
        prop_get(&watcher_props, "RegisteredStatusNotifierItems").unwrap_or_default();

    let mut items = Vec::with_capacity(services.len());
    for service in services {
        let (dest, path) = split_service(&service);
        if dest.is_empty() {
            continue;
        }
        let Ok(props) = get_all_props(&bus, dest, path, ITEM_IFACE) else {
            continue;
        };
        let id: String = prop_get(&props, "Id").unwrap_or_default();
        let title: String = prop_get(&props, "Title").unwrap_or_default();
        items.push(LiveTrayItem { service, id, title });
    }
    items
}

/// Runs [`discover_live_items`] on a background worker thread and sends the snapshot once ready.
pub fn discover_live_items_async() -> async_channel::Receiver<Vec<LiveTrayItem>> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(discover_live_items());
    });
    rx
}

fn split_service(entry: &str) -> (&str, &str) {
    let (bus, path) = entry
        .find('/')
        .map_or((entry, "/StatusNotifierItem"), |idx| entry.split_at(idx));
    (bus.trim_end_matches('@'), path)
}

fn get_all_props(
    bus: &Connection,
    dest: &str,
    path: &str,
    interface: &str,
) -> zbus::Result<HashMap<String, OwnedValue>> {
    bus.call_method(Some(dest), path, Some(PROPS_IFACE), "GetAll", &interface)?
        .body()
        .deserialize()
}

fn prop_get<T: TryFrom<OwnedValue>>(props: &HashMap<String, OwnedValue>, key: &str) -> Option<T> {
    props.get(key)?.try_clone().ok()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_status_notifier_service_formats() {
        assert_eq!(split_service(":1.5@/org/app"), (":1.5", "/org/app"));
        assert_eq!(
            split_service(":1.5/StatusNotifierItem"),
            (":1.5", "/StatusNotifierItem")
        );
        assert_eq!(
            split_service("org.kde.Item-1"),
            ("org.kde.Item-1", "/StatusNotifierItem")
        );
        assert_eq!(split_service("/bare/path"), ("", "/bare/path"));
    }

    #[test]
    fn live_item_names_fall_back_cleanly() {
        let item = LiveTrayItem {
            service: ":1.5/Item".into(),
            id: "rustdesk".into(),
            title: "RustDesk".into(),
        };
        assert_eq!(item.display_name(), "RustDesk");
        assert_eq!(item.config_key(), "rustdesk");
        assert_eq!(item.match_names(), ["rustdesk", "RustDesk"]);
    }
}
