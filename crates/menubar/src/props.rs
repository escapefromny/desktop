//! Reading an object's D-Bus properties.
use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

pub type Properties = HashMap<String, OwnedValue>;

/// Property `key` if it is there and is a `T`.
pub fn get<T: TryFrom<OwnedValue>>(p: &Properties, key: &str) -> Option<T> {
    p.get(key)?.try_clone().ok()?.try_into().ok()
}

/// A string property; empty if there is none.
pub fn text(p: &Properties, key: &str) -> String {
    get(p, key).unwrap_or_default()
}

pub fn all(bus: &Connection, name: &str, path: &str, interface: &str) -> zbus::Result<Properties> {
    bus.call_method(Some(name), path, Some("org.freedesktop.DBus.Properties"), "GetAll", &interface)?.body().deserialize()
}
