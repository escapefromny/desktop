//! The network: by cable, by Wi-Fi or both. They share one icon, which shows
//! the one in use.
pub mod wired;

use crate::rows::{Act, Mark, Row};
use crate::system;
use crate::wifi::{self, Wifi};
pub use wired::Wired;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    /// None without a card.
    pub wifi: Option<Wifi>,
    /// None without a port.
    pub wired: Option<Wired>,
    /// The cable is what is in use.
    pub by_cable: bool,
}

/// How the icon looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Wifi(wifi::Sign),
    Wired(Wired),
}

impl Net {
    /// None without anything to connect with.
    pub fn sign(&self) -> Option<Sign> {
        let wired = self.wired.map(Sign::Wired);
        let wifi = self.wifi.as_ref().map(|w| Sign::Wifi(w.sign()));
        if self.by_cable { wired.or(wifi) } else { wifi.or(wired) }
    }

    pub fn rows(&self) -> Vec<Row> {
        // A port without a cable is worth a word only if it is all there is.
        let wired = self.wired.filter(|w| *w != Wired::Unplugged || self.wifi.is_none());
        let mut rows: Vec<Row> = wired.map(|w| Row::Info { label: "Ethernet".into(), value: w.word().into() }).into_iter().collect();
        if let Some(wifi) = &self.wifi {
            rows.extend(wired.map(|_| Row::Separator));
            rows.extend(wifi.rows());
        } else {
            rows.push(Row::Separator);
        }
        let act = Some(Act::System(system::Item::Network));
        rows.extend(wired.map(|_| Row::Item { label: "Network Settings…".into(), keys: String::new(), mark: Mark::None, act }));
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Wired = Wired::Up { internet: true };

    fn labels(net: &Net) -> Vec<String> {
        net.rows().iter().map(|r| r.label().to_string()).collect()
    }

    #[test]
    fn the_icon_shows_the_one_in_use() {
        let idle = Sign::Wifi(wifi::Sign::Idle);
        let mut net = Net { wifi: Some(Wifi { on: true, ..Wifi::default() }), wired: Some(UP), by_cable: true };
        assert_eq!(net.sign(), Some(Sign::Wired(UP)));
        net.by_cable = false;
        assert_eq!(net.sign(), Some(idle));
        net.wifi = None;
        assert_eq!(net.sign(), Some(Sign::Wired(UP)), "it is all there is");
        assert_eq!(Net::default().sign(), None);
    }

    #[test]
    fn the_cable_comes_above_wifi() {
        let mut net = Net { wifi: Some(Wifi::default()), wired: Some(UP), by_cable: true };
        assert_eq!(labels(&net), ["Ethernet", "", "Wi-Fi", "", "Wi-Fi Settings…", "Network Settings…"]);
        assert!(matches!(&net.rows()[0], Row::Info { value, .. } if value == "Connected"));
        net.wired = Some(Wired::Unplugged);
        assert_eq!(labels(&net), ["Wi-Fi", "", "Wi-Fi Settings…"], "nothing about a port not used");
        net.wired = None;
        assert_eq!(labels(&net), ["Wi-Fi", "", "Wi-Fi Settings…"]);
    }

    #[test]
    fn without_wifi_there_is_only_the_cable() {
        let net = Net { wifi: None, wired: Some(Wired::Unplugged), by_cable: false };
        assert_eq!(labels(&net), ["Ethernet", "", "Network Settings…"]);
        assert!(matches!(&net.rows()[0], Row::Info { value, .. } if value == "Cable Unplugged"));
    }
}
