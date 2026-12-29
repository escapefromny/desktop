//! Wi-Fi: whether it is on, and the networks in reach.
pub mod join;
pub mod nm;
pub mod view;

use efnyui::menu::field::Secret;
use crate::rows::{Act, Mark, Row};
use crate::system;

/// What it takes to join a network.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lock {
    Open,
    /// A password. `sae`: by WPA3's way only, whose passwords can be short.
    Password { sae: bool },
    /// A user name, a certificate or something as old as WEP: more than the
    /// menu can ask for.
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Link {
    #[default]
    None,
    Joining,
    Up,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    /// Its name, which need not be text.
    pub ssid: Vec<u8>,
    /// 0 to 100.
    pub strength: u8,
    pub lock: Lock,
    /// Joined before, so its password is saved.
    pub known: bool,
    pub link: Link,
    /// Why it was not joined last time.
    pub trouble: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    pub on: bool,
    /// Turned off by a switch on the computer itself.
    pub blocked: bool,
    /// By name.
    pub networks: Vec<Network>,
}

/// Something to change.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    On(bool),
    /// Look for networks.
    Scan,
    Join { ssid: Vec<u8>, password: Option<Secret> },
    Leave,
}

/// How the icon looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Off,
    /// On, and with no network.
    Idle,
    Joining,
    /// With this many of its three waves.
    Up(u8),
}

/// Of three.
pub fn waves(strength: u8) -> u8 {
    match strength {
        0..40 => 1,
        40..65 => 2,
        _ => 3,
    }
}

impl Network {
    pub fn label(&self) -> String {
        String::from_utf8_lossy(&self.ssid).into_owned()
    }

    fn act(&self) -> Act {
        let join = || Act::Wifi(Wish::Join { ssid: self.ssid.clone(), password: None });
        match (self.link, self.lock) {
            (Link::Up | Link::Joining, _) => Act::Wifi(Wish::Leave),
            // A saved password that did not work is asked for again.
            _ if self.known && self.trouble.is_none() => join(),
            (_, Lock::Open) => join(),
            // WPA2's are 8 letters or more.
            (_, Lock::Password { sae }) => Act::AskPassword { ssid: self.ssid.clone(), least: if sae { 1 } else { 8 } },
            (_, Lock::Other) => Act::System(system::Item::Wifi),
        }
    }

    fn row(&self) -> Row {
        let note = match (self.link, &self.trouble) {
            (Link::Joining, _) => "Joining…".into(),
            (Link::None, Some(trouble)) => trouble.clone(),
            _ => String::new(),
        };
        Row::Network {
            label: self.label(),
            note,
            waves: waves(self.strength),
            locked: self.lock != Lock::Open,
            mark: if self.link == Link::Up { Mark::Check } else { Mark::None },
            act: self.act(),
        }
    }
}

impl Wifi {
    pub fn sign(&self) -> Sign {
        let linked = |link| self.networks.iter().find(|n| n.link == link);
        if !self.on {
            Sign::Off
        } else if linked(Link::Joining).is_some() {
            Sign::Joining
        } else {
            linked(Link::Up).map_or(Sign::Idle, |n| Sign::Up(waves(n.strength)))
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Switch { label: "Wi-Fi".into(), on: self.on, act: (!self.blocked).then_some(Act::Wifi(Wish::On(!self.on))) }];
        if self.blocked {
            rows.push(Row::Info { label: "Turned off by a switch on this computer".into(), value: String::new() });
        }
        if self.on {
            let (known, others): (Vec<_>, Vec<_>) = self.networks.iter().partition(|n| n.known || n.link != Link::None);
            for (title, networks) in [("Known Networks", known), ("Other Networks", others)] {
                if !networks.is_empty() {
                    rows.extend([Row::Separator, Row::Info { label: title.into(), value: String::new() }]);
                    rows.extend(networks.into_iter().map(Network::row));
                }
            }
            if self.networks.is_empty() {
                rows.extend([Row::Separator, Row::Info { label: "No Networks in Reach".into(), value: String::new() }]);
            }
        }
        let act = Some(Act::System(system::Item::Wifi));
        rows.extend([Row::Separator, Row::Item { label: "Wi-Fi Settings…".into(), keys: String::new(), mark: Mark::None, act }]);
        rows
    }

    /// Does `wish` here at once, ahead of NetworkManager.
    pub fn foresee(&mut self, wish: &Wish) {
        match wish {
            Wish::On(on) => self.on = *on,
            Wish::Scan => {}
            Wish::Join { ssid, .. } => self.networks.iter_mut().for_each(|n| {
                if n.ssid == *ssid {
                    (n.link, n.trouble) = (Link::Joining, None);
                } else {
                    n.link = Link::None;
                }
            }),
            Wish::Leave => self.networks.iter_mut().for_each(|n| n.link = Link::None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(name: &str, lock: Lock) -> Network {
        Network { ssid: name.into(), strength: 70, lock, known: false, link: Link::None, trouble: None }
    }

    #[test]
    fn choosing_a_network_does_what_it_takes() {
        let psk = Lock::Password { sae: false };
        let join = |name: &str| Act::Wifi(Wish::Join { ssid: name.into(), password: None });
        let ask = |least| Act::AskPassword { ssid: b"a".to_vec(), least };
        assert_eq!(network("a", Lock::Open).act(), join("a"));
        assert_eq!(network("a", psk).act(), ask(8));
        assert_eq!(network("a", Lock::Password { sae: true }).act(), ask(1));
        assert_eq!(network("a", Lock::Other).act(), Act::System(system::Item::Wifi));
        let known = Network { known: true, ..network("a", psk) };
        assert_eq!(known.act(), join("a"));
        assert_eq!(Network { trouble: Some("Wrong Password".into()), ..known.clone() }.act(), ask(8));
        assert_eq!(Network { link: Link::Up, ..known }.act(), Act::Wifi(Wish::Leave));
    }

    #[test]
    fn lists_known_networks_first() {
        let mut w = Wifi { on: true, blocked: false, networks: vec![network("cafe", Lock::Open), Network { known: true, ..network("home", Lock::Open) }] };
        let labels = |w: &Wifi| w.rows().iter().map(|r| r.label().to_string()).collect::<Vec<_>>();
        assert_eq!(labels(&w), ["Wi-Fi", "", "Known Networks", "home", "", "Other Networks", "cafe", "", "Wi-Fi Settings…"]);
        w.networks.clear();
        assert_eq!(labels(&w), ["Wi-Fi", "", "No Networks in Reach", "", "Wi-Fi Settings…"]);
        w.on = false;
        assert_eq!(labels(&w), ["Wi-Fi", "", "Wi-Fi Settings…"]);
        w.blocked = true;
        assert!(!w.rows()[0].live(), "there is no turning that on from here");
    }

    #[test]
    fn the_icon_says_how_it_is() {
        let mut w = Wifi { on: true, blocked: false, networks: vec![network("a", Lock::Open), network("b", Lock::Open)] };
        assert_eq!(w.sign(), Sign::Idle);
        w.networks[0].link = Link::Up;
        assert_eq!(w.sign(), Sign::Up(3));
        w.foresee(&Wish::Join { ssid: b"b".to_vec(), password: None });
        assert_eq!((w.sign(), w.networks[0].link), (Sign::Joining, Link::None));
        w.foresee(&Wish::Leave);
        assert_eq!(w.sign(), Sign::Idle);
        w.foresee(&Wish::On(false));
        assert_eq!(w.sign(), Sign::Off);
        assert_eq!([10, 39, 40, 64, 65, 100].map(waves), [1, 1, 2, 2, 3, 3]);
    }
}
