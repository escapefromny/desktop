//! The network by cable, as NetworkManager has it.
use zbus::zvariant::OwnedObjectPath;

use super::Net;
use crate::props::{get, Properties};
use crate::wifi::view::{Objects, DEVICE, NM, ROOT};
use crate::wifi::{Link, Wifi};

/// `DeviceType` of Ethernet.
const ETHERNET: u32 = 1;

/// From the least to the most of use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wired {
    Unplugged,
    /// Plugged in, and not used.
    Idle,
    Connecting,
    Up { internet: bool },
}

impl Wired {
    pub fn word(self) -> &'static str {
        match self {
            Wired::Unplugged => "Cable Unplugged",
            Wired::Idle => "Not Connected",
            Wired::Connecting => "Connecting…",
            Wired::Up { internet: false } => "No Internet",
            Wired::Up { internet: true } => "Connected",
        }
    }

    fn of(device: &Properties) -> Wired {
        match get::<u32>(device, "State").unwrap_or(0) {
            100 => {
                // One for each kind of address: 0 is not known, as when it is
                // not looked at, 1 to 3 are none or some, and 4 is all of it.
                let reach = ["Ip4Connectivity", "Ip6Connectivity"].map(|key| get::<u32>(device, key).unwrap_or(0));
                Wired::Up { internet: reach.contains(&4) || reach.contains(&0) }
            }
            40..100 => Wired::Connecting,
            30 | 110.. => Wired::Idle,
            _ => Wired::Unplugged,
        }
    }
}

/// Puts `wifi` and the cable together.
pub fn net(objects: &Objects, wifi: Option<Wifi>) -> Net {
    let path = |p: &Properties, key| get::<OwnedObjectPath>(p, key).filter(|p| p.as_str() != "/");
    let root = objects.iter().find(|(p, _)| p.as_str() == ROOT).and_then(|(_, o)| o.get(NM));
    // Beneath a VPN, if there is one.
    let primary = root.and_then(|r| path(r, "PrimaryConnection"));
    let ports = objects.values().filter_map(|o| o.get(DEVICE)).filter(|d| {
        get::<u32>(d, "DeviceType") == Some(ETHERNET) && get::<bool>(d, "Managed") == Some(true)
    });
    // Of many, the one in use, or else the one nearest to it.
    let best = ports.map(|d| (primary.is_some() && path(d, "ActiveConnection") == primary, Wired::of(d))).max();
    let over_wifi = wifi.as_ref().is_some_and(|w| w.networks.iter().any(|n| n.link == Link::Up));
    let by_cable = best.is_some_and(|(primary, wired)| matches!(wired, Wired::Up { .. }) && (primary || !over_wifi));
    Net { wifi, wired: best.map(|b| b.1), by_cable }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedValue, Value};

    fn value<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
        v.into().try_into().unwrap()
    }

    fn path(p: &str) -> OwnedObjectPath {
        OwnedObjectPath::try_from(p).unwrap()
    }

    /// A port in `state`, with `reach` for both kinds of address.
    fn port(state: u32, reach: [u32; 2], active: &str) -> Properties {
        [("DeviceType", value(ETHERNET)), ("Managed", value(true)), ("State", value(state)), ("Ip4Connectivity", value(reach[0])),
            ("Ip6Connectivity", value(reach[1])), ("ActiveConnection", value(path(active).into_inner()))]
            .map(|(k, v)| (k.to_string(), v)).into()
    }

    fn objects(primary: &str, ports: Vec<Properties>) -> Objects {
        let root = HashMap::from([("PrimaryConnection".to_string(), value(path(primary).into_inner()))]);
        let mut all: Objects = HashMap::from([(path(ROOT), HashMap::from([(NM.to_string(), root)]))]);
        all.extend(ports.into_iter().enumerate().map(|(i, p)| (path(&format!("/port/{i}")), HashMap::from([(DEVICE.to_string(), p)]))));
        all
    }

    #[test]
    fn says_how_the_cable_is() {
        let of = |state, reach| Wired::of(&port(state, reach, "/"));
        assert_eq!([20, 30, 50, 90, 110, 120].map(|s| of(s, [0, 0])), {
            use Wired::*;
            [Unplugged, Idle, Connecting, Connecting, Idle, Idle]
        });
        let up = |internet| Wired::Up { internet };
        assert_eq!(of(100, [4, 3]), up(true));
        assert_eq!(of(100, [3, 4]), up(true));
        assert_eq!(of(100, [3, 1]), up(false));
        assert_eq!(of(100, [2, 1]), up(false), "a page to sign in on");
        assert_eq!(of(100, [0, 0]), up(true), "nobody looks");
    }

    #[test]
    fn the_cable_is_in_use_when_it_is_the_way_out() {
        use crate::wifi::{Lock, Network};
        let home = Network { ssid: b"home".to_vec(), strength: 80, lock: Lock::Open, known: true, link: Link::Up, trouble: None };
        let wifi = |link| Some(Wifi { on: true, blocked: false, networks: vec![Network { link, ..home.clone() }] });
        let cable = |primary, state, link| net(&objects(primary, vec![port(state, [4, 4], "/a")]), wifi(link)).by_cable;
        assert!(cable("/a", 100, Link::Up));
        assert!(!cable("/b", 100, Link::Up), "Wi-Fi is");
        assert!(cable("/", 100, Link::None), "there is nothing else");
        assert!(!cable("/a", 50, Link::None), "not yet");
    }

    #[test]
    fn of_many_ports_it_shows_the_one_in_use() {
        let ports = || vec![port(20, [0, 0], "/"), port(100, [3, 3], "/a"), port(100, [4, 4], "/b")];
        assert_eq!(net(&objects("/a", ports()), None).wired, Some(Wired::Up { internet: false }));
        assert_eq!(net(&objects("/", ports()), None).wired, Some(Wired::Up { internet: true }));
        assert_eq!(net(&objects("/", vec![]), None), Net::default());
        let mut other = port(100, [4, 4], "/a");
        other.insert("Managed".into(), value(false));
        assert_eq!(net(&objects("/a", vec![other]), None).wired, None, "not NetworkManager's");
    }
}
