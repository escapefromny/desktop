//! Live StatusNotifierWatcher discovery over the session D-Bus, including
//! bare object-path registrations (e.g. Ayatana/libappindicator apps like RustDesk)
//! and live signal watching.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::fdo::DBusProxy;
use zbus::zvariant::OwnedValue;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_IFACE: &str = "org.kde.StatusNotifierItem";
const PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";
const DBUS_TIMEOUT: Duration = Duration::from_secs(2);

/// Live tray icon discovered from `org.kde.StatusNotifierWatcher`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveTrayItem {
    /// Resolved `<bus><path>` entry (e.g. `:1.42/org/ayatana/NotificationItem/rustdesk`).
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

/// Synchronously queries `org.kde.StatusNotifierWatcher` and fetches each active
/// item's `Id` and `Title`. Resolves bare object-path entries (Ayatana/AppIndicator)
/// by probing session bus peers in parallel, and skips `Status == "Passive"` items.
pub fn discover_live_items() -> Vec<LiveTrayItem> {
    let Some(bus) = session_bus() else {
        return Vec::new();
    };
    discover_on_bus(&bus)
}

/// Runs [`discover_live_items`] on a background worker thread and sends the snapshot once ready.
pub fn discover_live_items_async() -> async_channel::Receiver<Vec<LiveTrayItem>> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(discover_live_items());
    });
    rx
}

pub(super) fn session_bus() -> Option<Connection> {
    zbus::blocking::connection::Builder::session()
        .ok()?
        .method_timeout(DBUS_TIMEOUT)
        .build()
        .ok()
}

pub(super) fn discover_on_bus(bus: &Connection) -> Vec<LiveTrayItem> {
    let Ok(watcher_props) = get_all_props(bus, WATCHER, WATCHER_PATH, WATCHER) else {
        return Vec::new();
    };
    let raw: Vec<String> =
        prop_get(&watcher_props, "RegisteredStatusNotifierItems").unwrap_or_default();

    let bare_paths: Vec<String> = raw
        .iter()
        .filter(|s| s.starts_with('/'))
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let bare_owners = if bare_paths.is_empty() {
        HashMap::new()
    } else {
        find_bare_path_owners(bus, &bare_paths)
    };

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for entry in raw {
        if entry.starts_with('/') {
            if let Some(owners) = bare_owners.get(&entry) {
                for (dest, props) in owners {
                    let full = format!("{dest}{entry}");
                    if seen.insert(full.clone())
                        && let Some(item) = item_from_props(full, props)
                    {
                        items.push(item);
                    }
                }
            }
            continue;
        }
        let (dest, path) = split_service(&entry);
        if dest.is_empty() {
            continue;
        }
        let key = format!("{dest}{path}");
        if !seen.insert(key) {
            continue;
        }
        if let Ok(props) = get_all_props(bus, dest, path, ITEM_IFACE)
            && let Some(item) = item_from_props(entry, &props)
        {
            items.push(item);
        }
    }
    items.sort_by_cached_key(|i| (i.display_name().to_lowercase(), i.service.clone()));
    items
}

fn item_from_props(service: String, props: &HashMap<String, OwnedValue>) -> Option<LiveTrayItem> {
    let status: String = prop_get(props, "Status").unwrap_or_default();
    if status == "Passive" {
        return None;
    }
    let id: String = prop_get(props, "Id").unwrap_or_default();
    let title: String = prop_get(props, "Title").unwrap_or_default();
    Some(LiveTrayItem { service, id, title })
}

type PropsMap = HashMap<String, OwnedValue>;

/// Probes unique session bus peers in parallel to resolve bare object-path items.
fn find_bare_path_owners(
    bus: &Connection,
    paths: &[String],
) -> HashMap<String, Vec<(String, PropsMap)>> {
    let names = DBusProxy::new(bus)
        .and_then(|p| Ok(p.list_names()?))
        .unwrap_or_default();
    let peers: Vec<String> = names
        .iter()
        .map(ToString::to_string)
        .filter(|n| n.starts_with(':'))
        .collect();
    let mut found: HashMap<String, Vec<(String, PropsMap)>> = HashMap::new();
    std::thread::scope(|scope| {
        let jobs: Vec<_> = peers
            .iter()
            .map(|peer| scope.spawn(move || (peer.as_str(), probe_peer(bus, peer, paths))))
            .collect();
        for (peer, hits) in jobs.into_iter().filter_map(|j| j.join().ok()) {
            for (path, props) in hits {
                found
                    .entry(path)
                    .or_default()
                    .push((peer.to_owned(), props));
            }
        }
    });
    found
}

fn probe_peer(bus: &Connection, peer: &str, paths: &[String]) -> Vec<(String, PropsMap)> {
    let mut hits = Vec::new();
    for path in paths {
        match get_all_props(bus, peer, path, ITEM_IFACE) {
            Ok(props) if !props.is_empty() => hits.push((path.clone(), props)),
            Ok(_) | Err(zbus::Error::MethodError(..)) => {}
            Err(_) => break,
        }
    }
    hits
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
) -> zbus::Result<PropsMap> {
    bus.call_method(Some(dest), path, Some(PROPS_IFACE), "GetAll", &interface)?
        .body()
        .deserialize()
}

fn prop_get<T: TryFrom<OwnedValue>>(props: &PropsMap, key: &str) -> Option<T> {
    props.get(key)?.try_clone().ok()?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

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

    #[test]
    fn passive_status_items_are_filtered_out() {
        let mut passive = PropsMap::new();
        passive.insert("Status".into(), Value::from("Passive").try_into().unwrap());
        passive.insert("Id".into(), Value::from("livepatch").try_into().unwrap());
        assert!(item_from_props(":1.9/path".into(), &passive).is_none());

        let mut active = PropsMap::new();
        active.insert("Status".into(), Value::from("Active").try_into().unwrap());
        active.insert("Id".into(), Value::from("rustdesk").try_into().unwrap());
        active.insert("Title".into(), Value::from("RustDesk").try_into().unwrap());
        let item = item_from_props(":1.9/org/ayatana/NotificationItem/rustdesk".into(), &active)
            .expect("active item kept");
        assert_eq!(item.display_name(), "RustDesk");
        assert_eq!(item.config_key(), "rustdesk");
    }
}
