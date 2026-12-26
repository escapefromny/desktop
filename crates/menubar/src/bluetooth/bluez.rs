//! The threads that talk to BlueZ: one hears that something changed, one
//! reads what, and one does what is wished for.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_channel::Receiver;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, Value};

use super::rfkill::Rfkill;
use super::{Bluetooth, Device, Wish};
use crate::log;
use crate::nudge::{self, Nudge};
use crate::props::{get, text, Properties};
use crate::wifi::Link;

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
/// An adapter takes a moment to come back once its radio is on.
const TRIES: u32 = 20;
const AGAIN: Duration = Duration::from_millis(250);
/// For how long a device says that it could not be connected.
const COMPLAINT: Duration = Duration::from_secs(20);

type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

/// What BlueZ does not say of a device: that it is being connected (None),
/// or why that failed. By path.
type Going = Arc<Mutex<HashMap<String, Option<String>>>>;

fn lock(going: &Going) -> MutexGuard<'_, HashMap<String, Option<String>>> {
    going.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells `tell` of Bluetooth now and whenever it changes, until it returns
/// false, and does what is wished for. `connect` connects to the system's
/// bus; its answers may take the time that connecting a device does.
pub fn start(
    connect: impl Fn() -> zbus::Result<Connection>, rfkill: Rfkill, wishes: Receiver<Wish>,
    tell: impl Fn(Option<Bluetooth>) -> bool + Send + 'static,
) -> zbus::Result<()> {
    let (ears, eyes, hands) = (connect()?, connect()?, connect()?);
    let (nudge, nudged) = nudge::listen(&ears, BLUEZ, |_| ())?;
    let going = Going::default();
    std::thread::spawn({
        let (going, rfkill) = (going.clone(), rfkill.clone());
        move || {
            // Heard on for as long as it is read.
            let _ears = ears;
            // Told even if it is as before: the bar may have foreseen
            // something else, which was then refused.
            while tell(look(&eyes, &rfkill, &going)) && nudge::wait(&nudged) {}
        }
    });
    std::thread::spawn(move || obey(&hands, &rfkill, &wishes, &going, &nudge));
    Ok(())
}

fn objects(bus: &Connection) -> zbus::Result<Objects> {
    bus.call_method(Some(BLUEZ), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())?.body().deserialize()
}

/// The first adapter's path and properties.
fn adapter(objects: &Objects) -> Option<(&OwnedObjectPath, &Properties)> {
    objects.iter().filter_map(|(p, o)| Some((p, o.get(ADAPTER)?))).min_by_key(|(p, _)| p.as_str())
}

/// None without a Bluetooth radio.
fn look(bus: &Connection, rfkill: &Rfkill, going: &Going) -> Option<Bluetooth> {
    // An error is BlueZ not running, and no adapter.
    let objects = objects(bus).unwrap_or_default();
    let (radio, adapter) = (rfkill.state(), adapter(&objects));
    if adapter.is_none() && !radio.there {
        return None;
    }
    let on = adapter.is_some_and(|(_, a)| get(a, "Powered") == Some(true));
    // BlueZ takes a moment to notice the switch.
    let on = on && !radio.soft;
    let mut going = lock(going);
    let mut devices: Vec<Device> = objects.iter().filter_map(|(path, o)| {
        let d = o.get(DEVICE)?;
        let is = |key| get::<bool>(d, key) == Some(true);
        // Others are only passing by.
        if !is("Paired") && !is("Connected") {
            return None;
        }
        if is("Connected") {
            going.remove(path.as_str());
        }
        let (link, trouble) = match going.get(path.as_str()) {
            _ if is("Connected") => (Link::Up, None),
            Some(None) => (Link::Joining, None),
            Some(why) => (Link::None, why.clone()),
            None => (Link::None, None),
        };
        let battery = o.get(BATTERY).and_then(|b| get::<u8>(b, "Percentage"));
        Some(Device { path: path.to_string(), name: text(d, "Alias"), battery, link, trouble })
    }).collect();
    devices.sort_by_cached_key(|d| (d.name.to_lowercase(), d.path.clone()));
    Some(Bluetooth { on, blocked: radio.hard, devices })
}

fn obey(bus: &Connection, rfkill: &Rfkill, wishes: &Receiver<Wish>, going: &Going, nudge: &Nudge) {
    while let Ok(wish) = wishes.recv_blocking() {
        match wish {
            Wish::On(on) => {
                if let Err(e) = turn(bus, rfkill, on) {
                    log::line(format_args!("turning Bluetooth {} failed: {e}", if on { "on" } else { "off" }));
                }
            }
            Wish::Connect(path) => {
                lock(going).insert(path.clone(), None);
                // It takes as long as it takes to find that a device is away.
                let (bus, going, nudge) = (bus.clone(), going.clone(), nudge.clone());
                std::thread::spawn(move || {
                    if let Err(e) = call(&bus, &path, "Connect") {
                        let mut going = lock(&going);
                        // Unless it was given up meanwhile, which fails it too.
                        if let Some(state) = going.get_mut(&path) {
                            log::line(format_args!("connecting a Bluetooth device failed: {e}"));
                            *state = Some("Couldn’t Connect".into());
                        }
                    }
                    let _ = nudge.try_send(());
                    std::thread::sleep(COMPLAINT);
                    let mut going = lock(&going);
                    if going.get(&path).is_some_and(Option::is_some) {
                        going.remove(&path);
                        let _ = nudge.try_send(());
                    }
                });
            }
            Wish::Disconnect(path) => {
                lock(going).remove(&path);
                if let Err(e) = call(bus, &path, "Disconnect") {
                    log::line(format_args!("disconnecting a Bluetooth device failed: {e}"));
                }
            }
        }
        let _ = nudge.try_send(());
    }
}

fn call(bus: &Connection, device: &str, method: &str) -> zbus::Result<()> {
    bus.call_method(Some(BLUEZ), device, Some(DEVICE), method, &()).map(drop)
}

fn turn(bus: &Connection, rfkill: &Rfkill, on: bool) -> zbus::Result<()> {
    let power = |on: bool| -> zbus::Result<()> {
        let objects = objects(bus)?;
        let (path, _) = adapter(&objects).ok_or_else(|| zbus::Error::Failure("no adapter".into()))?;
        let to = (ADAPTER, "Powered", Value::from(on));
        bus.call_method(Some(BLUEZ), path, Some("org.freedesktop.DBus.Properties"), "Set", &to).map(drop)
    };
    // The radio's switch lasts, and is what the rest of the desktop looks at.
    // Without the right to it, or without one, there is the adapter's own.
    let switched = rfkill.state().there && rfkill.set(on).is_ok();
    if !on {
        return if switched { Ok(()) } else { power(false) };
    }
    let mut result = power(true);
    for _ in 1..TRIES {
        if result.is_ok() || !switched {
            break;
        }
        std::thread::sleep(AGAIN);
        result = power(true);
    }
    result
}
