//! The Wi-Fi threads against a stand-in NetworkManager on a bus of its own.
mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use common::{connect, Bus};
use efnyui::menu::field::Secret;
use efny_menubar::net::{Net, Wired};
use efny_menubar::wifi::{join, nm, Link, Lock, Network, Wifi, Wish};
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const NM: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const CARD: &str = "/org/freedesktop/NetworkManager/Devices/2";
const ACTIVE: &str = "/org/freedesktop/NetworkManager/ActiveConnection/1";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
/// The cable's port and connection.
const PORT: &str = "/org/freedesktop/NetworkManager/Devices/3";
const CABLE: &str = "/org/freedesktop/NetworkManager/ActiveConnection/9";
const RIGHT: &str = "correct horse";

type Props = HashMap<String, OwnedValue>;
type Settings = HashMap<String, Props>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Props>>;

fn path(p: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(p).unwrap()
}

fn value<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
    v.into().try_into().unwrap()
}

fn props(all: Vec<(&str, OwnedValue)>) -> Props {
    all.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// What NetworkManager knows: networks by access point, and saved ones with
/// their passwords.
struct World {
    on: bool,
    /// Name, strength and `RsnFlags` of each access point.
    points: Vec<(&'static str, u8, u32)>,
    saved: Vec<(OwnedObjectPath, String, Option<String>)>,
    /// The access point used, and the device's state and reason.
    using: Option<usize>,
    state: (u32, u32),
    log: Vec<String>,
    made: u32,
    /// Counts attempts: a later one, or leaving, ends an earlier one.
    turn: u32,
    /// The cable's state, and how far it reaches.
    cable: (u32, u32),
    /// The saved connection in use.
    of: Option<OwnedObjectPath>,
    /// When each saved connection was last up; 0 if it has only failed.
    stamps: HashMap<OwnedObjectPath, u64>,
    /// Attempts go no further by themselves.
    held: bool,
    /// Saved connections do not say what their settings are.
    mute: bool,
}

type Shared = Arc<Mutex<World>>;

fn point_path(i: usize) -> OwnedObjectPath {
    path(&format!("/org/freedesktop/NetworkManager/AccessPoint/{i}"))
}

impl World {
    fn device(&self) -> Props {
        let active = if self.using.is_some() { ACTIVE } else { "/" };
        props(vec![
            ("DeviceType", value(2u32)),
            ("Managed", value(true)),
            ("State", value(self.state.0)),
            ("StateReason", value(self.state)),
            ("ActiveConnection", value(path(active).into_inner())),
        ])
    }

    fn active(&self) -> Option<Props> {
        let state = match self.state.0 {
            100 => 2u32,
            40..100 => 1,
            _ => return None,
        };
        Some(props(vec![("State", value(state)), ("SpecificObject", value(point_path(self.using?).into_inner()))]))
    }

    fn objects(&self) -> Objects {
        let mut all: Objects = self.points.iter().enumerate().map(|(i, (name, strength, rsn))| {
            let p = props(vec![
                ("Ssid", value(name.as_bytes().to_vec())),
                ("Strength", value(*strength)),
                ("Flags", value(u32::from(*rsn != 0))),
                ("WpaFlags", value(0u32)),
                ("RsnFlags", value(*rsn)),
            ]);
            (point_path(i), HashMap::from([("org.freedesktop.NetworkManager.AccessPoint".to_string(), p)]))
        }).collect();
        let used = self.using.filter(|_| self.state.0 == 100).map_or(path("/"), point_path);
        // The cable is the way out whenever there is one.
        let primary = if self.cable.0 == 100 { CABLE } else if self.state.0 == 100 { ACTIVE } else { "/" };
        all.insert(path(PORT), HashMap::from([(DEVICE.into(), props(vec![
            ("DeviceType", value(1u32)),
            ("Managed", value(true)),
            ("State", value(self.cable.0)),
            ("Ip4Connectivity", value(self.cable.1)),
            ("Ip6Connectivity", value(self.cable.1)),
            ("ActiveConnection", value(path(if self.cable.0 >= 40 { CABLE } else { "/" }).into_inner())),
        ]))]));
        all.insert(path(ROOT), HashMap::from([(NM.into(), props(vec![("PrimaryConnection", value(path(primary).into_inner())), ("WirelessEnabled", value(self.on)), ("WirelessHardwareEnabled", value(true))]))]));
        all.insert(path(CARD), HashMap::from([
            (DEVICE.into(), self.device()),
            (format!("{DEVICE}.Wireless"), props(vec![("ActiveAccessPoint", value(used.into_inner()))])),
        ]));
        all.extend(self.active().map(|a| (path(ACTIVE), HashMap::from([("org.freedesktop.NetworkManager.Connection.Active".into(), a)]))));
        for (p, ..) in &self.saved {
            all.insert(p.clone(), HashMap::from([("org.freedesktop.NetworkManager.Settings.Connection".into(), Props::new())]));
        }
        all
    }

    /// Joins as NetworkManager does: a wrong password shows for a moment,
    /// and then the connection is gone.
    fn join(&mut self, saved: OwnedObjectPath, point: &OwnedObjectPath, password: Option<&str>) -> bool {
        self.of = Some(saved);
        self.using = (0..self.points.len()).find(|i| point_path(*i) == *point);
        let open = self.points[self.using.unwrap()].2 == 0;
        let right = open || password == Some(RIGHT);
        self.state = (50, 0);
        self.turn += 1;
        right
    }

    /// Moves the device on, stamping the saved connection as NetworkManager
    /// does: with the time on coming up and on going down from there, and with
    /// 0 on failing if it has no stamp.
    fn moved(&mut self, state: (u32, u32)) {
        if let Some(of) = &self.of {
            if (self.state.0 == 100) != (state.0 == 100) {
                self.stamps.insert(of.clone(), 1_700_000_000);
            } else if state.0 == 120 {
                self.stamps.entry(of.clone()).or_insert(0);
            }
        }
        self.state = state;
        if state.0 < 40 {
            self.using = None;
        }
    }

    /// Ends the attempt or the connection, leaving the device in this state.
    fn end(&mut self, state: (u32, u32)) {
        self.turn += 1;
        self.moved(state);
    }
}

fn later(shared: &Shared, bus: &Connection, right: bool, turn: u32) {
    let (shared, bus) = (shared.clone(), bus.clone());
    std::thread::spawn(move || {
        let steps: &[(u64, (u32, u32))] = if right { &[(150, (100, 0))] } else { &[(150, (60, 8)), (400, (120, 7)), (20, (30, 0))] };
        for (wait, state) in steps {
            std::thread::sleep(Duration::from_millis(*wait));
            let mut w = shared.lock().unwrap();
            if w.turn != turn || w.held {
                return;
            }
            w.moved(*state);
            drop(w);
            say(&bus);
        }
    });
}

fn say(bus: &Connection) {
    bus.emit_signal(None::<&str>, CARD, DEVICE, "StateChanged", &(1u32, 1u32, 0u32)).unwrap();
}

struct Manager(Shared);

#[zbus::interface(name = "org.freedesktop.NetworkManager")]
impl Manager {
    async fn activate_connection(
        &self, saved: OwnedObjectPath, _card: OwnedObjectPath, point: OwnedObjectPath, #[zbus(connection)] bus: &zbus::Connection,
    ) -> OwnedObjectPath {
        let mut w = self.0.lock().unwrap();
        let password = w.saved.iter().find(|s| s.0 == saved).and_then(|s| s.2.clone());
        let right = w.join(saved, &point, password.as_deref());
        w.log.push("activate".into());
        later(&self.0, &bus.clone().into(), right, w.turn);
        path(ACTIVE)
    }

    async fn add_and_activate_connection(
        &self, settings: Settings, _card: OwnedObjectPath, point: OwnedObjectPath, #[zbus(connection)] bus: &zbus::Connection,
    ) -> (OwnedObjectPath, OwnedObjectPath) {
        let mut w = self.0.lock().unwrap();
        let given = |key: &str| settings.get("802-11-wireless-security").and_then(|s| String::try_from(s.get(key)?.try_clone().unwrap()).ok());
        let (password, way) = (given("psk"), given("key-mgmt").unwrap_or_default());
        w.made += 1;
        let made = path(&format!("/org/freedesktop/NetworkManager/Settings/{}", 100 + w.made));
        let right = w.join(made.clone(), &point, password.as_deref());
        let name = w.points[w.using.unwrap()].0.to_string();
        w.saved.push((made.clone(), name, password));
        w.log.push(format!("add {way}"));
        later(&self.0, &bus.clone().into(), right, w.turn);
        (made, path(ACTIVE))
    }

    fn deactivate_connection(&self, _active: OwnedObjectPath) {
        let mut w = self.0.lock().unwrap();
        w.end((30, 39));
        w.log.push("deactivate".into());
    }

    #[zbus(property)]
    fn wireless_enabled(&self) -> bool {
        self.0.lock().unwrap().on
    }

    #[zbus(property)]
    fn set_wireless_enabled(&mut self, on: bool) {
        self.0.lock().unwrap().on = on;
    }
}

/// Every object: they are few, and answer from the world.
struct All(Shared);

#[zbus::interface(name = "org.freedesktop.DBus.ObjectManager")]
impl All {
    fn get_managed_objects(&self) -> Objects {
        self.0.lock().unwrap().objects()
    }
}

struct Card(Shared);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Device")]
impl Card {
    #[zbus(property)]
    fn state_reason(&self) -> (u32, u32) {
        self.0.lock().unwrap().state
    }
    #[zbus(property)]
    fn active_connection(&self) -> OwnedObjectPath {
        path(if self.0.lock().unwrap().using.is_some() { ACTIVE } else { "/" })
    }
}

struct Wireless(Shared);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Device.Wireless")]
impl Wireless {
    fn request_scan(&self, _how: Props) {
        self.0.lock().unwrap().log.push("scan".into());
    }
}

struct Active(Shared);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Connection.Active")]
impl Active {
    #[zbus(property)]
    fn state(&self) -> zbus::fdo::Result<u32> {
        let gone = || zbus::fdo::Error::UnknownObject("gone".into());
        u32::try_from(self.0.lock().unwrap().active().ok_or_else(gone)?.remove("State").unwrap()).map_err(|_| gone())
    }
}

/// A saved connection; there are some at every path that may be used.
struct Saved(Shared, OwnedObjectPath);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Settings.Connection")]
impl Saved {
    fn get_settings(&self) -> zbus::fdo::Result<Settings> {
        let w = self.0.lock().unwrap();
        if w.mute {
            return Err(zbus::fdo::Error::Failed("no answer".into()));
        }
        let name = w.saved.iter().find(|s| s.0 == self.1).map(|s| s.1.clone()).unwrap_or_default();
        // A stamp of 0 is left out, as NetworkManager does.
        let stamp = w.stamps.get(&self.1).filter(|t| **t != 0).map(|t| ("timestamp", value(*t)));
        // Never with the password.
        Ok(HashMap::from([
            ("connection".into(), props(stamp.into_iter().collect())),
            ("802-11-wireless".into(), props(vec![("ssid", value(name.into_bytes()))])),
            ("802-11-wireless-security".into(), props(vec![("key-mgmt", value("wpa-psk"))])),
            ("ipv4".into(), props(vec![("method", value("auto"))])),
        ]))
    }

    fn update(&self, settings: Settings) {
        let mut w = self.0.lock().unwrap();
        assert!(settings.contains_key("ipv4"), "the other settings are kept");
        let password = String::try_from(settings["802-11-wireless-security"]["psk"].try_clone().unwrap()).unwrap();
        w.saved.iter_mut().find(|s| s.0 == self.1).unwrap().2 = Some(password);
        w.log.push("update".into());
    }

    fn delete(&self) {
        let mut w = self.0.lock().unwrap();
        w.saved.retain(|s| s.0 != self.1);
        w.log.push("delete".into());
    }
}

struct Test {
    world: Shared,
    nm: Connection,
    wish: Sender<Wish>,
    heard: Receiver<Net>,
    bus: Bus,
}

fn test() -> Test {
    let bus = Bus::new();
    let home = path("/org/freedesktop/NetworkManager/Settings/1");
    let world = Arc::new(Mutex::new(World {
        on: true,
        points: vec![("cafe", 40, 0x188), ("cafe", 80, 0x188), ("home", 60, 0x588), ("Park", 30, 0), ("wpa3", 50, 0x408), ("", 99, 0x188)],
        saved: vec![(home, "home".into(), Some(RIGHT.into()))],
        using: None,
        state: (30, 0),
        log: vec![],
        made: 0,
        turn: 0,
        cable: (20, 0),
        of: None,
        stamps: HashMap::new(),
        held: false,
        mute: false,
    }));
    let mut nm = Builder::address(bus.1.as_str()).unwrap()
        .serve_at("/org/freedesktop", All(world.clone())).unwrap()
        .serve_at(ROOT, Manager(world.clone())).unwrap()
        .serve_at(CARD, Card(world.clone())).unwrap()
        .serve_at(CARD, Wireless(world.clone())).unwrap()
        .serve_at(ACTIVE, Active(world.clone())).unwrap();
    for i in [1, 101, 102, 103] {
        let p = path(&format!("/org/freedesktop/NetworkManager/Settings/{i}"));
        nm = nm.serve_at(p.clone(), Saved(world.clone(), p)).unwrap();
    }
    let nm = nm.name(NM).unwrap().build().unwrap();
    let (wish, wishes) = async_channel::unbounded();
    let (tell, heard) = async_channel::unbounded();
    nm::start(|| connect(&bus.1), wishes, move |w| tell.send_blocking(w).is_ok()).unwrap();
    Test { world, nm, wish, heard, bus }
}

impl Test {
    fn until(&self, wanted: impl Fn(&Wifi) -> bool) -> Wifi {
        self.net(|n| n.wifi.as_ref().is_some_and(&wanted)).wifi.unwrap()
    }

    /// Puts the cable in this state, and waits for what is told then.
    fn cable(&self, state: u32, reach: u32, wanted: impl Fn(&Net) -> bool) -> Net {
        self.world.lock().unwrap().cable = (state, reach);
        say(&self.nm);
        self.net(wanted)
    }

    fn net(&self, wanted: impl Fn(&Net) -> bool) -> Net {
        let end = Instant::now() + Duration::from_secs(8);
        let mut last = Net::default();
        while Instant::now() < end {
            match self.heard.try_recv() {
                Ok(n) if wanted(&n) => return n,
                Ok(n) => last = n,
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("it never came; last was {last:#?}")
    }

    fn join(&self, name: &str, password: Option<&str>) {
        self.wish.send_blocking(Wish::Join { ssid: name.into(), password: password.map(|p| Secret(p.into())) }).unwrap();
    }

    fn log(&self) -> Vec<String> {
        std::mem::take(&mut self.world.lock().unwrap().log)
    }

    /// Joins `cafe` here, the stand-in going only where `look` takes it: that
    /// is run each time the join asks whether it is still wanted, so between
    /// one look at NetworkManager and the next.
    fn join_cafe(&self, look: impl Fn(&Connection) -> bool) -> Result<(), join::Failed> {
        self.world.lock().unwrap().held = true;
        let bus = self.bus.connect();
        join::join(&bus, b"cafe", Some(&Secret(RIGHT.into())), || look(&bus)).unwrap()
    }

    /// The networks that are saved.
    fn saved(&self) -> Vec<String> {
        self.world.lock().unwrap().saved.iter().map(|s| s.1.clone()).collect()
    }
}

fn find<'a>(w: &'a Wifi, name: &str) -> &'a Network {
    w.networks.iter().find(|n| n.label() == name).unwrap()
}

fn up(name: &'static str) -> impl Fn(&Wifi) -> bool {
    move |w| find(w, name).link == Link::Up
}

#[test]
fn reads_the_networks() {
    let t = test();
    let w = t.until(|_| true);
    assert!(w.on && !w.blocked);
    let seen: Vec<_> = w.networks.iter().map(|n| (n.label(), n.strength, n.known, n.lock)).collect();
    let psk = Lock::Password { sae: false };
    assert_eq!(seen, [
        ("cafe".into(), 80, false, psk),
        ("home".into(), 60, true, psk),
        ("Park".into(), 30, false, Lock::Open),
        ("wpa3".into(), 50, false, Lock::Password { sae: true }),
    ], "by name, once each, and not the one that hides");
}

#[test]
fn joins_with_a_password_and_leaves() {
    let t = test();
    t.join("cafe", Some(RIGHT));
    let w = t.until(up("cafe"));
    assert!(find(&w, "cafe").known);
    assert_eq!(t.log(), ["add wpa-psk"]);
    t.wish.send_blocking(Wish::Leave).unwrap();
    // Said by the stand-in only when asked to.
    std::thread::sleep(Duration::from_millis(200));
    say(&t.nm);
    t.until(|w| find(w, "cafe").link == Link::None);
    assert_eq!(t.log(), ["deactivate"]);
    t.join("wpa3", Some(RIGHT));
    t.until(up("wpa3"));
    assert_eq!(t.log(), ["add sae"]);
}

#[test]
fn a_network_that_came_up_unseen_is_kept_on_leaving() {
    let t = test();
    let result = t.join_cafe(|bus| {
        t.world.lock().unwrap().moved((100, 0));
        bus.call_method(Some(NM), ROOT, Some(NM), "DeactivateConnection", &path(ACTIVE)).unwrap();
        false
    });
    assert_eq!(result, Err(join::Failed::Dropped));
    assert_eq!(t.log(), ["add wpa-psk", "deactivate"]);
    assert_eq!(t.saved(), ["home", "cafe"]);
}

#[test]
fn a_network_that_came_up_unseen_is_kept_on_switching() {
    let t = test();
    let result = t.join_cafe(|bus| {
        {
            let mut w = t.world.lock().unwrap();
            w.moved((100, 0));
            w.held = false;
        }
        assert_eq!(join::join(bus, b"Park", None, || true).unwrap(), Ok(()));
        false
    });
    assert_eq!(result, Err(join::Failed::Dropped));
    assert_eq!(t.log(), ["add wpa-psk", "add "]);
    assert_eq!(t.saved(), ["home", "cafe", "Park"]);
}

#[test]
fn a_network_that_came_and_went_unseen_is_kept() {
    let t = test();
    let result = t.join_cafe(|_| {
        let mut w = t.world.lock().unwrap();
        w.moved((100, 0));
        w.end((30, 39));
        true
    });
    assert_eq!(result, Err(join::Failed::Because("Couldn’t Join")));
    assert_eq!(t.log(), ["add wpa-psk", "deactivate"]);
    assert_eq!(t.saved(), ["home", "cafe"]);
}

#[test]
fn a_network_left_before_it_came_up_is_forgotten() {
    let t = test();
    let result = t.join_cafe(|bus| {
        bus.call_method(Some(NM), ROOT, Some(NM), "DeactivateConnection", &path(ACTIVE)).unwrap();
        false
    });
    assert_eq!(result, Err(join::Failed::Dropped));
    assert_eq!(t.log(), ["add wpa-psk", "deactivate", "delete"]);
    assert_eq!(t.saved(), ["home"]);
}

#[test]
fn a_network_is_kept_when_there_is_no_telling_whether_it_came_up() {
    let t = test();
    let result = t.join_cafe(|_| {
        t.world.lock().unwrap().mute = true;
        false
    });
    assert_eq!(result, Err(join::Failed::Dropped));
    assert_eq!(t.log(), ["add wpa-psk"]);
    assert_eq!(t.saved(), ["home", "cafe"]);
}

#[test]
fn a_wrong_password_is_told_and_nothing_is_left_of_it() {
    let t = test();
    t.join("cafe", Some("wrong password"));
    let w = t.until(|w| find(w, "cafe").trouble.is_some());
    assert_eq!(find(&w, "cafe").trouble.as_deref(), Some("Wrong Password"));
    assert_eq!(t.log(), ["add wpa-psk", "deactivate", "delete"]);
    assert_eq!(t.world.lock().unwrap().saved.len(), 1);
    t.join("cafe", Some(RIGHT));
    let w = t.until(up("cafe"));
    assert_eq!(find(&w, "cafe").trouble, None);
}

#[test]
fn a_known_network_needs_no_password_until_it_changes() {
    let t = test();
    t.join("home", None);
    t.until(up("home"));
    assert_eq!(t.log(), ["activate"]);
    t.world.lock().unwrap().saved[0].2 = Some("changed since".into());
    t.join("home", None);
    t.until(|w| find(w, "home").trouble.is_some());
    assert_eq!(t.log(), ["activate", "deactivate"], "what was saved before stays");
    t.join("home", Some(RIGHT));
    t.until(up("home"));
    assert_eq!(t.log(), ["update", "activate"]);
}

#[test]
fn turns_off_and_on_and_looks_around() {
    let t = test();
    t.wish.send_blocking(Wish::On(false)).unwrap();
    t.until(|w| !w.on);
    t.wish.send_blocking(Wish::On(true)).unwrap();
    t.until(|w| w.on);
    t.wish.send_blocking(Wish::Scan).unwrap();
    t.join("Park", None);
    t.until(up("Park"));
    assert_eq!(t.log(), ["scan", "add "], "an open one needs nothing");
    t.join("gone", None);
    std::thread::sleep(Duration::from_millis(300));
    assert!(t.log().is_empty());
}

#[test]
fn a_cable_takes_over_from_wifi_and_gives_way_again() {
    let t = test();
    t.join("home", None);
    t.until(up("home"));
    let up = |internet| Some(Wired::Up { internet });
    let net = t.cable(50, 0, |n| n.wired == Some(Wired::Connecting));
    assert!(!net.by_cable, "not yet");
    let net = t.cable(100, 4, |n| n.wired == up(true));
    assert!(net.by_cable && find(net.wifi.as_ref().unwrap(), "home").link == Link::Up, "both are up");
    assert!(t.cable(100, 3, |n| n.wired == up(false)).by_cable);
    assert!(!t.cable(20, 0, |n| n.wired == Some(Wired::Unplugged)).by_cable);
}
