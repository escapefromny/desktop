//! Reads NetworkManager's objects, all of which come in one answer.
use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::OwnedObjectPath;

use super::{Link, Lock, Network, Wifi};
use crate::props::{get, Properties};

pub const NM: &str = "org.freedesktop.NetworkManager";
pub const ROOT: &str = "/org/freedesktop/NetworkManager";
pub const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
pub const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
pub const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
pub const SAVED: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
/// `DeviceType` of Wi-Fi.
const WIFI: u32 = 2;

pub type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;
pub type Settings = HashMap<String, Properties>;

pub fn objects(bus: &Connection) -> zbus::Result<Objects> {
    let manager = Some("org.freedesktop.DBus.ObjectManager");
    bus.call_method(Some(NM), "/org/freedesktop", manager, "GetManagedObjects", &())?.body().deserialize()
}

/// The Wi-Fi network each saved connection is for. Kept between reads, as
/// each takes a call of its own.
#[derive(Debug, Default)]
pub struct Saved(HashMap<OwnedObjectPath, Vec<u8>>);

impl Saved {
    pub fn forget(&mut self) {
        self.0.clear();
    }

    pub fn learn(&mut self, bus: &Connection, objects: &Objects) {
        self.0.retain(|path, _| objects.contains_key(path));
        for path in objects.iter().filter(|(_, o)| o.contains_key(SAVED)).map(|(p, _)| p) {
            if !self.0.contains_key(path) {
                self.0.insert(path.clone(), settings(bus, path).ok().and_then(|s| get(s.get("802-11-wireless")?, "ssid")).unwrap_or_default());
            }
        }
    }

    pub fn of(&self, ssid: &[u8]) -> Option<&OwnedObjectPath> {
        // The lowest path, so that it is always the same one.
        self.0.iter().filter(|(_, s)| *s == ssid).map(|(p, _)| p).min_by_key(|p| p.as_str())
    }
}

/// A saved connection's settings, without its secrets.
pub fn settings(bus: &Connection, path: &OwnedObjectPath) -> zbus::Result<Settings> {
    bus.call_method(Some(NM), path, Some(SAVED), "GetSettings", &())?.body().deserialize()
}

/// The Wi-Fi card and its properties.
pub fn card(objects: &Objects) -> Option<(&OwnedObjectPath, &HashMap<String, Properties>)> {
    objects.iter().filter(|(_, o)| {
        o.get(DEVICE).is_some_and(|d| get::<u32>(d, "DeviceType") == Some(WIFI) && get::<bool>(d, "Managed") == Some(true))
    }).min_by_key(|(p, _)| p.as_str())
}

fn lock(point: &Properties) -> Lock {
    const PRIVACY: u32 = 0x1;
    const PSK: u32 = 0x100;
    const SAE: u32 = 0x400;
    const OWE: u32 = 0x800 | 0x1000;
    let flags = |key| get::<u32>(point, key).unwrap_or(0);
    match flags("WpaFlags") | flags("RsnFlags") {
        0 if flags("Flags") & PRIVACY == 0 => Lock::Open,
        ways if ways & PSK != 0 => Lock::Password { sae: false },
        ways if ways & SAE != 0 => Lock::Password { sae: true },
        // Encrypted, but anyone can join.
        ways if ways & OWE != 0 => Lock::Open,
        _ => Lock::Other,
    }
}

fn ssid(point: &Properties) -> Option<Vec<u8>> {
    get::<Vec<u8>>(point, "Ssid").filter(|s| !s.is_empty())
}

/// The strongest access point of the network `name`.
pub fn point<'a>(objects: &'a Objects, name: &[u8]) -> Option<(&'a OwnedObjectPath, Lock)> {
    let points = objects.iter().filter_map(|(path, o)| Some((path, o.get(POINT)?)));
    let ours = points.filter(|(_, p)| ssid(p).as_deref() == Some(name));
    ours.max_by_key(|(path, p)| (get::<u8>(p, "Strength"), path.as_str())).map(|(path, p)| (path, lock(p)))
}

/// The card's network, and whether it is up yet.
fn current(objects: &Objects, card: &HashMap<String, Properties>) -> Option<(Vec<u8>, Link)> {
    let device = card.get(DEVICE)?;
    let link = match get::<u32>(device, "State")? {
        100 => Link::Up,
        40..100 => Link::Joining,
        _ => return None,
    };
    let point = |path: OwnedObjectPath| ssid(objects.get(&path)?.get(POINT)?);
    // While joining, the card may still name the last one, or none.
    let wanted = || get::<OwnedObjectPath>(objects.get(&get::<OwnedObjectPath>(device, "ActiveConnection")?)?.get(ACTIVE)?, "SpecificObject").and_then(point);
    let joined = || get::<OwnedObjectPath>(card.get(WIRELESS)?, "ActiveAccessPoint").and_then(point);
    let name = if link == Link::Up { joined().or_else(wanted) } else { wanted().or_else(joined) };
    name.map(|n| (n, link))
}

/// None without a Wi-Fi card.
pub fn wifi(objects: &Objects, saved: &Saved, trouble: Option<&(Vec<u8>, String)>) -> Option<Wifi> {
    let (_, card) = card(objects)?;
    let root = objects.iter().find(|(p, _)| p.as_str() == ROOT).and_then(|(_, o)| o.get(NM));
    let is = |key| root.and_then(|r| get::<bool>(r, key));
    let now = current(objects, card);
    let mut networks: Vec<Network> = vec![];
    for (name, p) in objects.values().filter_map(|o| o.get(POINT)).filter_map(|p| Some((ssid(p)?, p))) {
        let strength = get::<u8>(p, "Strength").unwrap_or(0);
        if let Some(n) = networks.iter_mut().find(|n| n.ssid == name) {
            // One network often has many access points.
            if strength > n.strength {
                (n.strength, n.lock) = (strength, lock(p));
            }
            continue;
        }
        let link = now.as_ref().filter(|(n, _)| *n == name).map_or(Link::None, |(_, link)| *link);
        let trouble = trouble.filter(|(n, _)| *n == name).map(|(_, why)| why.clone());
        networks.push(Network { strength, lock: lock(p), known: saved.of(&name).is_some(), link, trouble, ssid: name });
    }
    networks.sort_by_cached_key(|n| (n.label().to_lowercase(), n.ssid.clone()));
    Some(Wifi { on: is("WirelessEnabled").unwrap_or(false), blocked: is("WirelessHardwareEnabled") == Some(false), networks })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(wpa: u32, rsn: u32, flags: u32) -> Lock {
        let value = |v: u32| zbus::zvariant::Value::from(v).try_into().unwrap();
        lock(&HashMap::from([("WpaFlags".into(), value(wpa)), ("RsnFlags".into(), value(rsn)), ("Flags".into(), value(flags))]))
    }

    #[test]
    fn tells_the_locks_apart() {
        assert_eq!(with(0, 0, 0), Lock::Open);
        assert_eq!(with(0, 0, 1), Lock::Other, "WEP");
        assert_eq!(with(0, 0x188, 3), Lock::Password { sae: false }, "WPA2");
        assert_eq!(with(0, 0x588, 3), Lock::Password { sae: false }, "WPA2 and WPA3");
        assert_eq!(with(0, 0x488, 3), Lock::Password { sae: true }, "WPA3 only");
        assert_eq!(with(0x144, 0, 1), Lock::Password { sae: false }, "the first WPA");
        assert_eq!(with(0, 0x288, 1), Lock::Other, "with a user name");
        assert_eq!(with(0, 0x888, 1), Lock::Open, "OWE");
    }
}
