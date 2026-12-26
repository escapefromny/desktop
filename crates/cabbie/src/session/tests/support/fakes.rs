//! Fakes at the session's edges: a notification daemon on the private
//! bus, and the daemon's I/O (devices in, keys out) with no real device.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cabbie_core::DeviceId;
use cabbie_devices::daemon::{Backend, Leds, Opened, RawEvent, Sink, Sleeper};
use cabbie_devices::facts::{Bits, Caps, DeviceFacts, EV_KEY, EV_LED, LED_CAPSL, LED_NUML};
use cabbie_devices::linux::open::OpenError;
use cabbie_devices::linux::translate::Kind;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use super::bus::PrivateBus;

/// One `Notify` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub summary: String,
    pub body: String,
}

/// `org.freedesktop.Notifications`, recording what it is asked to show.
#[derive(Clone, Default)]
pub struct Notifications {
    pub shown: Arc<Mutex<Vec<Shown>>>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Notifications {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let mut shown = self.shown.lock().unwrap();
        shown.push(Shown { summary, body });
        shown.len() as u32
    }
}

impl Notifications {
    /// Serves on `bus` until the returned connection is dropped.
    pub fn serve(bus: &PrivateBus) -> (Notifications, Connection) {
        let fake = Notifications::default();
        let conn = bus
            .bus()
            .builder()
            .unwrap()
            .name("org.freedesktop.Notifications")
            .unwrap()
            .serve_at("/org/freedesktop/Notifications", fake.clone())
            .unwrap()
            .build()
            .unwrap();
        (fake, conn)
    }

    pub fn summaries(&self) -> Vec<String> {
        let shown = self.shown.lock().unwrap();
        shown.iter().map(|s| s.summary.clone()).collect()
    }
}

/// What the fake output and backend saw.
#[derive(Clone, Default)]
pub struct Seen {
    /// Key events written to the output keyboard, as (code, value).
    pub keys: Arc<Mutex<Vec<(u16, i32)>>>,
    /// Devices opened and still open.
    pub open: Arc<Mutex<Vec<DeviceId>>>,
}

impl Seen {
    pub fn take_keys(&self) -> Vec<(u16, i32)> {
        std::mem::take(&mut *self.keys.lock().unwrap())
    }
}

pub struct FakeSink(pub Seen);

impl Sink for FakeSink {
    fn key(&mut self, code: u16, value: i32) -> io::Result<()> {
        self.0.keys.lock().unwrap().push((code, value));
        Ok(())
    }
    fn pointer(&mut self, _events: &[RawEvent]) -> io::Result<()> {
        Ok(())
    }
    fn release_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub struct NoSleep;

impl Sleeper for NoSleep {
    fn sleep(&mut self, _d: Duration) {}
}

/// A backend over a fixed list of devices; every open succeeds, and a
/// device with LEDs reports them off.
pub struct FakeBackend {
    pub devices: Vec<(String, DeviceFacts)>,
    pub seen: Seen,
}

impl Backend for FakeBackend {
    fn list(&mut self) -> io::Result<Vec<String>> {
        Ok(self.devices.iter().map(|(e, _)| e.clone()).collect())
    }
    fn facts(&mut self, event: &str) -> io::Result<DeviceFacts> {
        let found = self.devices.iter().find(|(e, _)| e == event);
        found
            .map(|(_, f)| f.clone())
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
    fn open(&mut self, event: &str, dev: DeviceId, _kind: Kind) -> Result<Opened, OpenError> {
        self.seen.open.lock().unwrap().push(dev);
        let led = self.facts(event).is_ok_and(|f| !f.caps.led.is_empty());
        Ok(Opened::Ready(led.then_some(Leds {
            numlock: false,
            capslock: false,
        })))
    }
    fn close(&mut self, dev: DeviceId) {
        self.seen.open.lock().unwrap().retain(|d| *d != dev);
    }
    fn set_leds(&mut self, _dev: DeviceId, _leds: Leds) {}
}

/// A USB keyboard named `name`: every code from ESC to F12, and Num Lock
/// and Caps Lock LEDs.
pub fn keyboard(event: u32, name: &str) -> (String, DeviceFacts) {
    let mut key = Bits::default();
    for code in 1..=88 {
        key.set(code);
    }
    let facts = DeviceFacts {
        node: format!("/dev/input/event{event}"),
        devpath: format!("/devices/pci0000:00/usb1/1-{event}/input/input{event}"),
        name: name.into(),
        phys: format!("usb-0000:00:14.0-{event}/input0"),
        bus: 0x03,
        vendor: 0x05ac,
        product: 0x0200 + event as u16,
        version: 1,
        caps: Caps {
            ev: Bits::of(&[0, EV_KEY, EV_LED]),
            key,
            led: Bits::of(&[LED_NUML, LED_CAPSL]),
            ..Caps::default()
        },
        ..DeviceFacts::default()
    };
    (format!("event{event}"), facts)
}
