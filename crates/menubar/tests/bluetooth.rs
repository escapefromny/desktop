//! The Bluetooth threads against a stand-in BlueZ on a bus of its own, and a
//! stand-in for the kernel's radio switch.
mod common;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use common::{connect, Bus};
use efny_menubar::bluetooth::{bluez, rfkill::Rfkill, Bluetooth, Device, Wish};
use efny_menubar::wifi::Link;
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const ADAPTER: &str = "/org/bluez/hci0";
const HEADPHONES: &str = "/org/bluez/hci0/dev_1";
const MOUSE: &str = "/org/bluez/hci0/dev_2";
const STRANGER: &str = "/org/bluez/hci0/dev_3";

type Props = HashMap<String, OwnedValue>;

fn value<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
    v.into().try_into().unwrap()
}

#[derive(Default)]
struct World {
    powered: bool,
    /// The adapter is gone, as it is on some computers while it is off.
    gone: bool,
    connected: Vec<&'static str>,
}

type Shared = Arc<Mutex<World>>;

/// Everything, at BlueZ's root.
struct All(Shared);

#[zbus::interface(name = "org.freedesktop.DBus.ObjectManager")]
impl All {
    fn get_managed_objects(&self) -> HashMap<OwnedObjectPath, HashMap<String, Props>> {
        let w = self.0.lock().unwrap();
        if w.gone {
            return HashMap::new();
        }
        let path = |p: &str| OwnedObjectPath::try_from(p).unwrap();
        let device = |p: &str, name: &str, paired: bool| {
            let props = [("Alias", value(name)), ("Paired", value(paired)), ("Connected", value(w.connected.contains(&p)))];
            (path(p), HashMap::from([("org.bluez.Device1".to_string(), props.map(|(k, v)| (k.to_string(), v)).into())]))
        };
        let mut all = HashMap::from([device(HEADPHONES, "Headphones", true), device(MOUSE, "a mouse", true), device(STRANGER, "Stranger", false)]);
        let battery = HashMap::from([("Percentage".to_string(), value(70u8))]);
        all.get_mut(&path(HEADPHONES)).unwrap().insert("org.bluez.Battery1".into(), battery);
        all.insert(path(ADAPTER), HashMap::from([("org.bluez.Adapter1".into(), HashMap::from([("Powered".into(), value(w.powered))]))]));
        all
    }
}

struct Adapter(Shared);

#[zbus::interface(name = "org.bluez.Adapter1")]
impl Adapter {
    #[zbus(property)]
    fn powered(&self) -> bool {
        self.0.lock().unwrap().powered
    }
    #[zbus(property)]
    fn set_powered(&mut self, on: bool) -> zbus::fdo::Result<()> {
        let mut w = self.0.lock().unwrap();
        if w.gone {
            return Err(zbus::fdo::Error::Failed("no adapter".into()));
        }
        w.powered = on;
        Ok(())
    }
}

/// The mouse is out of reach. The others connect, after a moment.
struct Dev(Shared, &'static str);

#[zbus::interface(name = "org.bluez.Device1")]
impl Dev {
    async fn connect(&self) -> zbus::fdo::Result<()> {
        // Others are answered meanwhile, as BlueZ does.
        let (done, wait) = async_channel::bounded(1);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let _ = done.send_blocking(());
        });
        let _ = wait.recv().await;
        if self.1 == MOUSE {
            return Err(zbus::fdo::Error::Failed("br-connection-page-timeout".into()));
        }
        self.0.lock().unwrap().connected.push(self.1);
        Ok(())
    }
    fn disconnect(&self) {
        self.0.lock().unwrap().connected.retain(|c| *c != self.1);
    }
}

struct Test {
    world: Shared,
    wish: Sender<Wish>,
    heard: Receiver<Option<Bluetooth>>,
    radio: PathBuf,
    _bluez: Option<Connection>,
    _dir: tempfile::TempDir,
    _bus: Bus,
}

/// With a radio switch if `radio`, and BlueZ if `bluez`.
fn test(radio: bool, bluez: bool) -> Test {
    let bus = Bus::new();
    let dir = tempfile::tempdir().unwrap();
    let rfkill = Rfkill { list: dir.path().join("list"), device: dir.path().join("rfkill") };
    let switch = rfkill.list.join("rfkill0");
    if radio {
        std::fs::create_dir_all(&switch).unwrap();
        for (file, text) in [("type", "bluetooth"), ("soft", "0"), ("hard", "0")] {
            std::fs::write(switch.join(file), text).unwrap();
        }
        std::fs::write(&rfkill.device, "").unwrap();
    }
    let world = Shared::default();
    world.lock().unwrap().powered = true;
    let serve = || {
        Builder::address(bus.1.as_str())?
            .serve_at("/", All(world.clone()))?
            .serve_at(ADAPTER, Adapter(world.clone()))?
            .serve_at(HEADPHONES, Dev(world.clone(), HEADPHONES))?
            .serve_at(MOUSE, Dev(world.clone(), MOUSE))?
            .name("org.bluez")?
            .build()
    };
    let bluez = bluez.then(|| serve().unwrap());
    let (wish, wishes) = async_channel::unbounded();
    let (tell, heard) = async_channel::unbounded();
    bluez::start(|| connect(&bus.1), rfkill, wishes, move |b| tell.send_blocking(b).is_ok()).unwrap();
    Test { world, wish, heard, radio: switch, _bluez: bluez, _dir: dir, _bus: bus }
}

impl Test {
    fn wish(&self, w: Wish) {
        self.wish.send_blocking(w).unwrap();
    }

    fn until(&self, wanted: impl Fn(&Option<Bluetooth>) -> bool) -> Option<Bluetooth> {
        let end = Instant::now() + Duration::from_secs(8);
        let mut last = None;
        while Instant::now() < end {
            match self.heard.try_recv() {
                Ok(b) if wanted(&b) => return b,
                Ok(b) => last = b,
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("it never came; last was {last:#?}")
    }

    /// Until the device at `path` is as `wanted` says.
    fn device(&self, path: &str, wanted: impl Fn(&Device) -> bool) -> Device {
        let find = |b: &Option<Bluetooth>| b.as_ref()?.devices.iter().find(|d| d.path == path).cloned();
        find(&self.until(|b| find(b).is_some_and(|d| wanted(&d)))).unwrap()
    }
}

#[test]
fn lists_paired_devices_by_name() {
    let t = test(true, true);
    let b = t.until(|_| true).unwrap();
    assert!(b.on && !b.blocked);
    assert_eq!(b.devices.iter().map(|d| (d.name.as_str(), d.battery)).collect::<Vec<_>>(), [("a mouse", None), ("Headphones", Some(70))]);
}

#[test]
fn connects_and_disconnects() {
    let t = test(true, true);
    t.wish(Wish::Connect(HEADPHONES.into()));
    t.device(HEADPHONES, |d| d.link == Link::Joining);
    t.device(HEADPHONES, |d| d.link == Link::Up);
    t.wish(Wish::Disconnect(HEADPHONES.into()));
    t.device(HEADPHONES, |d| d.link == Link::None);
}

#[test]
fn a_device_out_of_reach_says_so_and_holds_up_nothing() {
    let t = test(true, true);
    t.wish(Wish::Connect(MOUSE.into()));
    t.wish(Wish::Connect(HEADPHONES.into()));
    t.until(|b| b.as_ref().unwrap().devices.iter().all(|d| d.link == Link::Joining));
    let both = t.until(|b| b.as_ref().unwrap().devices.iter().all(|d| d.link != Link::Joining)).unwrap();
    assert_eq!((both.devices[0].link, both.devices[0].trouble.as_deref()), (Link::None, Some("Couldn’t Connect")));
    assert_eq!(both.devices[1].link, Link::Up);
    // Given up before it failed: nothing to complain of.
    t.wish(Wish::Connect(MOUSE.into()));
    t.device(MOUSE, |d| d.link == Link::Joining);
    t.wish(Wish::Disconnect(MOUSE.into()));
    std::thread::sleep(Duration::from_millis(700));
    let last = std::iter::from_fn(|| t.heard.try_recv().ok()).last().unwrap().unwrap();
    assert_eq!(last.devices[0].trouble, None);
}

#[test]
fn turns_off_with_the_radios_switch_and_comes_back_from_nothing() {
    let t = test(true, true);
    t.until(|b| b.as_ref().unwrap().on);
    t.wish(Wish::On(false));
    std::thread::sleep(Duration::from_millis(300));
    assert!(t.world.lock().unwrap().powered, "left to the switch");
    // What the kernel does then.
    std::fs::write(t.radio.join("soft"), "1").unwrap();
    t.world.lock().unwrap().gone = true;
    t.wish(Wish::Disconnect(MOUSE.into()));
    t.until(|b| b.as_ref().is_some_and(|b| !b.on && b.devices.is_empty()));

    t.wish(Wish::On(true));
    std::thread::sleep(Duration::from_millis(400));
    std::fs::write(t.radio.join("soft"), "0").unwrap();
    *t.world.lock().unwrap() = World::default();
    t.until(|b| b.as_ref().is_some_and(|b| b.on));
    assert!(t.world.lock().unwrap().powered);
}

#[test]
fn without_a_switch_it_uses_the_adapters_own() {
    let t = test(false, true);
    t.wish(Wish::On(false));
    t.until(|b| b.as_ref().is_some_and(|b| !b.on));
    assert!(!t.world.lock().unwrap().powered);
    t.wish(Wish::On(true));
    t.until(|b| b.as_ref().is_some_and(|b| b.on));
}

#[test]
fn a_computer_without_bluetooth_has_none() {
    assert_eq!(test(false, false).until(|_| true), None);
    let off = test(true, false).until(|_| true).unwrap();
    assert!(!off.on, "a radio that is off is still there to turn on");
}
