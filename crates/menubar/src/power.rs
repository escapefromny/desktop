//! The batteries, from UPower: the computer's own, and those of a mouse or
//! headphones. And the power modes, from power-profiles-daemon.
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::OwnedObjectPath;
use zbus::MatchRule;

use crate::log;
use crate::props::{self, get, Properties};
use crate::rows::{Act, Mark, Row};
use crate::system;

const UPOWER: &str = "org.freedesktop.UPower";
const PATH: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
/// Under UPower's path, so its changes are heard with the rest.
const PROFILES: &str = "org.freedesktop.UPower.PowerProfiles";
const PROFILES_PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
/// All the computer's batteries as one.
const WHOLE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
/// Red at this and below, on battery.
const LOW: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Charging,
    Discharging,
    Full,
    /// Plugged in, and held below full on purpose.
    Held,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub state: State,
    /// Seconds to full or empty; 0 while not known.
    pub left: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Power {
    /// None in a computer without one.
    pub battery: Option<Battery>,
    /// Other devices' names and charge.
    pub others: Vec<(String, u8)>,
    pub modes: Modes,
}

/// The power modes there are, by the daemon's names, and the one in use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modes {
    pub all: Vec<String>,
    pub now: String,
}

/// Switches to `mode`.
pub fn switch(mode: &str) -> Vec<&str> {
    vec!["busctl", "--system", "set-property", PROFILES, PROFILES_PATH, PROFILES, "ActiveProfile", "s", mode]
}

fn mode_name(mode: &str) -> &str {
    match mode {
        "power-saver" => "Power Saver",
        "balanced" => "Balanced",
        "performance" => "Performance",
        other => other,
    }
}

impl Battery {
    pub fn plugged(&self) -> bool {
        matches!(self.state, State::Charging | State::Full | State::Held)
    }

    pub fn low(&self) -> bool {
        self.percent <= LOW && !self.plugged()
    }

    fn status(&self) -> String {
        let time = format!("{}:{:02}", self.left / 3600, self.left / 60 % 60);
        match self.state {
            State::Full => "Fully Charged".into(),
            State::Held => "Plugged In, Not Charging".into(),
            State::Unknown => "Status Unknown".into(),
            // Under a minute is as good as not known.
            _ if self.left < 60 => "Estimating Time…".into(),
            State::Charging => format!("{time} Until Full"),
            State::Discharging => format!("{time} Remaining"),
        }
    }
}

impl Power {
    pub fn rows(&self) -> Vec<Row> {
        let info = |label: &str, value: String| Row::Info { label: label.into(), value };
        let mut rows = vec![];
        if let Some(b) = &self.battery {
            rows.extend([info("Battery", format!("{}%", b.percent)), info(&b.status(), String::new()), Row::Separator]);
        }
        // One mode is no choice.
        if self.modes.all.len() > 1 {
            rows.push(info("Power Mode", String::new()));
            rows.extend(self.modes.all.iter().map(|mode| Row::Item {
                label: mode_name(mode).into(),
                keys: String::new(),
                mark: if *mode == self.modes.now { Mark::Dot } else { Mark::None },
                act: Some(Act::PowerMode(mode.clone())),
            }));
            rows.push(Row::Separator);
        }
        if !self.others.is_empty() {
            rows.extend(self.others.iter().map(|(name, percent)| info(name, format!("{percent}%"))));
            rows.push(Row::Separator);
        }
        let act = Some(Act::System(system::Item::Power));
        rows.push(Row::Item { label: "Power Settings…".into(), keys: String::new(), mark: Mark::None, act });
        rows
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn percent(p: &Properties) -> u8 {
    get::<f64>(p, "Percentage").unwrap_or(0.0).round().clamp(0.0, 100.0) as u8
}

fn battery(p: &Properties) -> Option<Battery> {
    if get::<bool>(p, "IsPresent") != Some(true) {
        return None;
    }
    let time = |key| get::<i64>(p, key).unwrap_or(0).max(0);
    let (state, left) = match get::<u32>(p, "State") {
        Some(1) => (State::Charging, time("TimeToFull")),
        Some(2 | 3 | 6) => (State::Discharging, time("TimeToEmpty")),
        Some(4) => (State::Full, 0),
        Some(5) => (State::Held, 0),
        _ => (State::Unknown, 0),
    };
    Some(Battery { percent: percent(p), state, left })
}

/// Another device's name and charge, if it is one and has ever reported.
fn other(p: &Properties) -> Option<(String, u8)> {
    let kind = get::<u32>(p, "Type")?;
    let heard = get::<u64>(p, "UpdateTime").unwrap_or(0) > 0;
    // Types 0 to 4 are none, mains, the computer's batteries, a UPS, a monitor.
    if get::<bool>(p, "PowerSupply") != Some(false) || get::<bool>(p, "IsPresent") != Some(true) || kind < 5 || !heard {
        return None;
    }
    let name = get::<String>(p, "Model").map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
    let what = match kind {
        5 => "Mouse",
        6 => "Keyboard",
        8 => "Phone",
        10 => "Tablet",
        12 => "Game Controller",
        13 => "Pen",
        14 => "Touchpad",
        17 => "Headset",
        18 => "Speakers",
        19 => "Headphones",
        _ => "Other Device",
    };
    Some((name.unwrap_or_else(|| what.into()), percent(p)))
}

/// None without the daemon, which not every computer has.
fn modes(bus: &Connection) -> Option<Modes> {
    let p = props::all(bus, PROFILES, PROFILES_PATH, PROFILES).ok()?;
    let profiles: Vec<Properties> = get(&p, "Profiles")?;
    let all = profiles.iter().filter_map(|p| get(p, "Profile")).collect();
    Some(Modes { all, now: get(&p, "ActiveProfile")? })
}

fn read(bus: &Connection) -> zbus::Result<Power> {
    let device = |path: &str| props::all(bus, UPOWER, path, DEVICE);
    let paths: Vec<OwnedObjectPath> = bus.call_method(Some(UPOWER), PATH, Some(UPOWER), "EnumerateDevices", &())?.body().deserialize()?;
    let mut others: Vec<_> = paths.iter().filter_map(|path| other(&device(path.as_str()).ok()?)).collect();
    others.sort();
    Ok(Power { battery: battery(&device(WHOLE)?), others, modes: Modes::default() })
}

/// Tells `tell` of the batteries now and whenever they change, on a thread of
/// its own, until it returns false. `bus` is the system's.
pub fn watch(bus: Connection, tell: impl Fn(Power) -> bool + Send + 'static) -> zbus::Result<()> {
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).path_namespace(PATH)?.build();
    // Listening before the first look, so no change is missed.
    let mut heard = MessageIterator::for_match_rule(rule, &bus, None)?;
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            let mut power = read(&bus).unwrap_or_else(|e| {
                log::line(format_args!("reading the batteries failed: {e}"));
                Power::default()
            });
            power.modes = modes(&bus).unwrap_or_default();
            if last.as_ref() != Some(&power) {
                if !tell(power.clone()) {
                    return;
                }
                last = Some(power);
            }
            if !matches!(heard.next(), Some(Ok(_))) {
                return;
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(p: &Power) -> Vec<String> {
        p.rows().iter().map(|r| match r {
            Row::Info { label, value } => format!("{label} {value}").trim_end().to_string(),
            r => r.label().to_string(),
        }).collect()
    }

    fn on(percent: u8, state: State, left: i64) -> Power {
        Power { battery: Some(Battery { percent, state, left }), ..Power::default() }
    }

    #[test]
    fn says_how_it_is_doing() {
        let status = |state, left| labels(&on(50, state, left))[1].clone();
        assert_eq!(status(State::Discharging, 9665), "2:41 Remaining");
        assert_eq!(status(State::Charging, 300), "0:05 Until Full");
        assert_eq!(status(State::Discharging, 0), "Estimating Time…");
        assert_eq!(status(State::Full, 0), "Fully Charged");
        assert_eq!(status(State::Held, 0), "Plugged In, Not Charging");
        assert_eq!(status(State::Unknown, 0), "Status Unknown");
    }

    #[test]
    fn lists_other_devices_and_goes_without_a_battery() {
        let mut p = on(62, State::Discharging, 9665);
        p.others = vec![("MX Master".into(), 80)];
        assert_eq!(labels(&p), ["Battery 62%", "2:41 Remaining", "", "MX Master 80%", "", "Power Settings…"]);
        p.battery = None;
        assert_eq!(labels(&p), ["MX Master 80%", "", "Power Settings…"]);
        assert!(p.rows().iter().filter(|r| r.live()).count() == 1);
    }

    #[test]
    fn offers_the_power_modes() {
        let mut p = on(62, State::Discharging, 9665);
        p.modes = Modes { all: ["power-saver", "balanced", "turbo"].map(String::from).into(), now: "balanced".into() };
        assert_eq!(labels(&p)[3..7], ["Power Mode", "Power Saver", "Balanced", "turbo"]);
        let rows = p.rows();
        assert!(matches!(&rows[5], Row::Item { mark: Mark::Dot, act: Some(Act::PowerMode(m)), .. } if m == "balanced"));
        assert!(matches!(&rows[4], Row::Item { mark: Mark::None, .. }));
        p.modes.all.truncate(1);
        assert!(!labels(&p).contains(&"Power Mode".to_string()));
        assert_eq!(switch("balanced").last(), Some(&"balanced"));
    }

    #[test]
    fn low_only_on_battery() {
        let low = |percent, state| Battery { percent, state, left: 0 }.low();
        assert!(low(20, State::Discharging) && !low(21, State::Discharging) && !low(5, State::Charging));
    }
}
