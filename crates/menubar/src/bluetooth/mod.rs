//! Bluetooth: whether it is on, and the devices paired with this computer.
pub mod bluez;
pub mod rfkill;

use crate::rows::{Act, Mark, Row};
use crate::system;
use crate::wifi::Link;

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// BlueZ's name for it.
    pub path: String,
    pub name: String,
    pub battery: Option<u8>,
    pub link: Link,
    /// Why it was not connected last time.
    pub trouble: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bluetooth {
    pub on: bool,
    /// Turned off by a switch on the computer itself.
    pub blocked: bool,
    /// By name.
    pub devices: Vec<Device>,
}

/// Something to change. Devices are given by their path.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    On(bool),
    Connect(String),
    Disconnect(String),
}

/// How the icon looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Off,
    On,
    /// Something is connected.
    Up,
}

impl Device {
    fn row(&self) -> Row {
        let note = match (self.link, &self.trouble, self.battery) {
            (Link::Joining, ..) => "Connecting…".into(),
            (Link::None, Some(trouble), _) => trouble.clone(),
            (Link::Up, _, Some(percent)) => format!("{percent}%"),
            _ => String::new(),
        };
        // While connecting, a click gives up.
        let wish = if self.link == Link::None { Wish::Connect } else { Wish::Disconnect };
        Row::Choice {
            label: self.name.clone(),
            note,
            mark: if self.link == Link::Up { Mark::Check } else { Mark::None },
            act: Act::Bluetooth(wish(self.path.clone())),
        }
    }
}

impl Bluetooth {
    pub fn sign(&self) -> Sign {
        match self.devices.iter().any(|d| d.link == Link::Up) {
            _ if !self.on => Sign::Off,
            true => Sign::Up,
            false => Sign::On,
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let info = |label: &str| Row::Info { label: label.into(), value: String::new() };
        let act = (!self.blocked).then_some(Act::Bluetooth(Wish::On(!self.on)));
        let mut rows = vec![Row::Switch { label: "Bluetooth".into(), on: self.on, act }];
        if self.blocked {
            rows.push(info("Turned off by a switch on this computer"));
        }
        if self.on {
            rows.extend([Row::Separator, info(if self.devices.is_empty() { "No Paired Devices" } else { "Devices" })]);
            rows.extend(self.devices.iter().map(Device::row));
        }
        let act = Some(Act::System(system::Item::Bluetooth));
        rows.extend([Row::Separator, Row::Item { label: "Bluetooth Settings…".into(), keys: String::new(), mark: Mark::None, act }]);
        rows
    }

    /// Does `wish` here at once, ahead of BlueZ.
    pub fn foresee(&mut self, wish: &Wish) {
        let (path, link) = match wish {
            Wish::On(on) => {
                self.on = *on;
                return;
            }
            Wish::Connect(path) => (path, Link::Joining),
            Wish::Disconnect(path) => (path, Link::None),
        };
        if let Some(d) = self.devices.iter_mut().find(|d| d.path == *path) {
            (d.link, d.trouble) = (link, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, link: Link) -> Device {
        Device { path: format!("/{name}"), name: name.into(), battery: Some(80), link, trouble: None }
    }

    #[test]
    fn a_click_connects_or_disconnects() {
        let row = |d: Device| match d.row() {
            Row::Choice { note, mark, act: Act::Bluetooth(wish), .. } => (note, mark, wish),
            r => panic!("{r:?}"),
        };
        assert_eq!(row(device("a", Link::None)), (String::new(), Mark::None, Wish::Connect("/a".into())), "its battery is old news");
        assert_eq!(row(device("a", Link::Up)), ("80%".into(), Mark::Check, Wish::Disconnect("/a".into())));
        assert_eq!(row(device("a", Link::Joining)), ("Connecting…".into(), Mark::None, Wish::Disconnect("/a".into())));
        let failed = Device { trouble: Some("Couldn’t Connect".into()), ..device("a", Link::None) };
        assert_eq!(row(failed).0, "Couldn’t Connect");
    }

    #[test]
    fn lists_devices_only_when_on() {
        let mut b = Bluetooth { on: true, blocked: false, devices: vec![device("a", Link::None)] };
        let labels = |b: &Bluetooth| b.rows().iter().map(|r| r.label().to_string()).collect::<Vec<_>>();
        assert_eq!(labels(&b), ["Bluetooth", "", "Devices", "a", "", "Bluetooth Settings…"]);
        b.devices.clear();
        assert_eq!(labels(&b)[2], "No Paired Devices");
        b.on = false;
        assert_eq!(labels(&b), ["Bluetooth", "", "Bluetooth Settings…"]);
        b.blocked = true;
        assert!(!b.rows()[0].live());
    }

    #[test]
    fn the_icon_says_how_it_is() {
        let mut b = Bluetooth { on: true, blocked: false, devices: vec![device("a", Link::None), device("b", Link::Up)] };
        assert_eq!(b.sign(), Sign::Up);
        b.foresee(&Wish::Disconnect("/b".into()));
        assert_eq!(b.sign(), Sign::On);
        b.foresee(&Wish::Connect("/a".into()));
        assert_eq!((b.sign(), b.devices[0].link), (Sign::On, Link::Joining));
        b.foresee(&Wish::On(false));
        assert_eq!(b.sign(), Sign::Off);
    }
}
