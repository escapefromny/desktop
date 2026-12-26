//! The battery thread against a stand-in UPower on a bus of its own.
mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{connect, next, Bus};
use efny_menubar::power::{self, Battery, Modes, Power, State};
use zbus::blocking::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, Value};

const UPOWER: &str = "org.freedesktop.UPower";
const PATH: &str = "/org/freedesktop/UPower";
const WHOLE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";

struct Manager(Vec<&'static str>);

#[zbus::interface(name = "org.freedesktop.UPower")]
impl Manager {
    fn enumerate_devices(&self) -> Vec<OwnedObjectPath> {
        self.0.iter().map(|p| OwnedObjectPath::try_from(*p).unwrap()).collect()
    }
}

#[derive(Clone, Debug)]
struct Facts {
    kind: u32,
    supply: bool,
    present: bool,
    updated: u64,
    model: &'static str,
    percent: f64,
    state: u32,
    empty: i64,
    full: i64,
}

const LAPTOP: Facts = Facts { kind: 2, supply: true, present: true, updated: 1, model: "", percent: 61.6, state: 2, empty: 9665, full: 0 };
const MOUSE: Facts = Facts { kind: 5, supply: false, present: true, updated: 1, model: "MX Master", percent: 80.0, state: 2, empty: 0, full: 0 };

/// Answers GetAll as UPower does.
struct Device(Arc<Mutex<Facts>>);

#[zbus::interface(name = "org.freedesktop.UPower.Device")]
impl Device {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> u32 {
        self.0.lock().unwrap().kind
    }
    #[zbus(property)]
    fn power_supply(&self) -> bool {
        self.0.lock().unwrap().supply
    }
    #[zbus(property)]
    fn is_present(&self) -> bool {
        self.0.lock().unwrap().present
    }
    #[zbus(property)]
    fn update_time(&self) -> u64 {
        self.0.lock().unwrap().updated
    }
    #[zbus(property)]
    fn model(&self) -> String {
        self.0.lock().unwrap().model.into()
    }
    #[zbus(property)]
    fn percentage(&self) -> f64 {
        self.0.lock().unwrap().percent
    }
    #[zbus(property)]
    fn state(&self) -> u32 {
        self.0.lock().unwrap().state
    }
    #[zbus(property)]
    fn time_to_empty(&self) -> i64 {
        self.0.lock().unwrap().empty
    }
    #[zbus(property)]
    fn time_to_full(&self) -> i64 {
        self.0.lock().unwrap().full
    }
}

fn watched(bus: &Bus) -> async_channel::Receiver<Power> {
    let (tell, heard) = async_channel::unbounded();
    power::watch(connect(&bus.1).unwrap(), move |p| tell.send_blocking(p).is_ok()).unwrap();
    heard
}

#[test]
fn reads_the_batteries_and_hears_them_change() {
    let bus = Bus::new();
    let whole = Arc::new(Mutex::new(LAPTOP));
    let silent = Facts { model: "Stylus", percent: 0.0, updated: 0, kind: 10, ..MOUSE };
    let unnamed = Facts { model: " ", kind: 19, percent: 45.0, ..MOUSE };
    let devices = [
        ("/org/freedesktop/UPower/devices/battery_BAT1", LAPTOP),
        ("/org/freedesktop/UPower/devices/line_power", Facts { kind: 1, ..LAPTOP }),
        ("/org/freedesktop/UPower/devices/mouse", MOUSE),
        ("/org/freedesktop/UPower/devices/stylus", silent),
        ("/org/freedesktop/UPower/devices/phones", unnamed),
    ];
    let mut upower = Builder::address(bus.1.as_str()).unwrap()
        .serve_at(PATH, Manager(devices.iter().map(|d| d.0).collect())).unwrap()
        .serve_at(WHOLE, Device(whole.clone())).unwrap();
    for (path, facts) in devices {
        upower = upower.serve_at(path, Device(Arc::new(Mutex::new(facts)))).unwrap();
    }
    let upower = upower.name(UPOWER).unwrap().build().unwrap();

    let heard = watched(&bus);
    let others = vec![("Headphones".to_string(), 45), ("MX Master".to_string(), 80)];
    let first = Power { battery: Some(Battery { percent: 62, state: State::Discharging, left: 9665 }), others: others.clone(), modes: Modes::default() };
    assert_eq!(next(&heard), first, "the mouse and headphones, not the silent stylus or the parts of the whole");

    let changed = || {
        let what: HashMap<&str, Value<'_>> = HashMap::from([("Percentage", Value::from(1.0))]);
        let gone: Vec<&str> = vec![];
        upower.emit_signal(None::<&str>, WHOLE, "org.freedesktop.DBus.Properties", "PropertiesChanged", &("org.freedesktop.UPower.Device", what, gone)).unwrap();
    };
    changed();
    std::thread::sleep(Duration::from_millis(100));
    assert!(heard.is_empty(), "nothing new to say");
    for (state, full, want, left) in [(1, 1200, State::Charging, 1200), (4, 0, State::Full, 0), (5, 0, State::Held, 0), (0, 0, State::Unknown, 0)] {
        *whole.lock().unwrap() = Facts { state, full, percent: 99.7, ..LAPTOP };
        changed();
        assert_eq!(next(&heard), Power { battery: Some(Battery { percent: 100, state: want, left }), others: others.clone(), modes: Modes::default() });
    }
    whole.lock().unwrap().present = false;
    changed();
    assert_eq!(next(&heard).battery, None);
}

#[test]
fn without_upower_there_is_no_battery() {
    let bus = Bus::new();
    assert_eq!(next(&watched(&bus)), Power::default());
}

struct Profiles(String);

#[zbus::interface(name = "org.freedesktop.UPower.PowerProfiles")]
impl Profiles {
    #[zbus(property)]
    fn active_profile(&self) -> String {
        self.0.clone()
    }
    #[zbus(property)]
    fn set_active_profile(&mut self, to: String) {
        self.0 = to;
    }
    #[zbus(property)]
    fn profiles(&self) -> Vec<HashMap<String, Value<'static>>> {
        let one = |name: &'static str| HashMap::from([("Profile".to_string(), Value::from(name)), ("Driver".to_string(), Value::from("x"))]);
        vec![one("power-saver"), one("balanced")]
    }
}

#[test]
fn switches_the_power_mode_and_hears_of_it() {
    let bus = Bus::new();
    let _daemon = Builder::address(bus.1.as_str()).unwrap()
        .serve_at("/org/freedesktop/UPower/PowerProfiles", Profiles("balanced".into())).unwrap()
        .name("org.freedesktop.UPower.PowerProfiles").unwrap()
        .build().unwrap();
    let heard = watched(&bus);
    let modes = |now: &str| Modes { all: vec!["power-saver".into(), "balanced".into()], now: now.into() };
    assert_eq!(next(&heard).modes, modes("balanced"), "without UPower too");
    let [program, args @ ..] = &power::switch("power-saver")[..] else { panic!() };
    let done = std::process::Command::new(program).args(args).env("DBUS_SYSTEM_BUS_ADDRESS", &bus.1).status().unwrap();
    assert!(done.success());
    assert_eq!(next(&heard).modes, modes("power-saver"));
}
