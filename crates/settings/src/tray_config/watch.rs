//! Background D-Bus watcher for `org.kde.StatusNotifierWatcher` registrations.

use std::time::Duration;

use zbus::MatchRule;
use zbus::blocking::MessageIterator;
use zbus::blocking::fdo::DBusProxy;

use super::live::{LiveTrayItem, discover_on_bus, session_bus};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const DBUS_SERVICE: &str = "org.freedesktop.DBus";

/// Watches `org.kde.StatusNotifierWatcher` signals on a background thread and
/// emits updated snapshots whenever tray apps appear, disappear, or the watcher
/// restarts. Stops automatically once the returned receiver is dropped.
pub fn watch_live_items() -> async_channel::Receiver<Vec<LiveTrayItem>> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        let (Some(ears), Some(mouth)) = (session_bus(), session_bus()) else {
            return;
        };
        let Ok(proxy) = DBusProxy::new(&ears) else {
            return;
        };
        let heard = MessageIterator::from(&ears);
        let rules = [
            MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface(WATCHER)
                .map(|b| b.build()),
            MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(DBUS_SERVICE)
                .and_then(|b| b.interface(DBUS_SERVICE))
                .and_then(|b| b.member("NameOwnerChanged"))
                .and_then(|b| b.arg(0, WATCHER))
                .map(|b| b.build()),
        ];
        for rule in rules.into_iter().flatten() {
            let _ = proxy.add_match_rule(rule);
        }

        let mut last = discover_on_bus(&mouth);
        if tx.send_blocking(last.clone()).is_err() {
            return;
        }

        for msg in heard {
            if msg.is_err() {
                return;
            }
            // Brief settle so newly registered items export their properties.
            std::thread::sleep(Duration::from_millis(150));
            let next = discover_on_bus(&mouth);
            if next != last {
                last = next.clone();
                if tx.send_blocking(next).is_err() {
                    return;
                }
            } else if tx.is_closed() {
                return;
            }
        }
    });
    rx
}
