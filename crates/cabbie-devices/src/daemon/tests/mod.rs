//! Fakes for every trait the daemon uses, and the tests that drive it.

mod buttons;
mod effects;
mod engine;
mod events;
mod fake_engine;
mod fixed;
mod held;
mod held_paths;
mod hotplug;
mod lifecycle;
mod locks;
mod logs;
mod observe;
mod pointer;
mod pointer_pending;
mod real;
mod refresh;
mod reload;
mod rig;
mod udev;
mod unplugged;

pub use fake_engine::*;
pub use real::*;
pub use rig::*;

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cabbie_config::settings::SettingError;
use cabbie_config::{Config, Features, Key, Setting, SettingValue, Settings, Throttle};
use cabbie_core::PointerActivity::{self, Button, Motion};
use cabbie_core::{DeviceId, DeviceInfo, Effect, KeyValue, OutEvent, Source};

use super::*;
use crate::facts::DeviceFacts;
use crate::fixtures;
use crate::linux::open::OpenError;
use crate::linux::translate::Kind;
use crate::mode::Mode;

pub(crate) fn zero_throttle() -> Throttle {
    fixtures::config("[throttle]\npre_ms = 0\npost_ms = 0\n").throttle()
}

pub fn key(name: &str) -> Key {
    Key::from_name(name).unwrap()
}

/// Everything the fakes saw, in order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Op {
    Key(u16, i32),
    Pointer(Vec<RawEvent>),
    ReleaseAll,
    Sleep(Duration),
    Open(String, DeviceId, Kind),
    Close(DeviceId),
    Leds(DeviceId, Leds),
    Effect(Effect, String),
    // From the fake engine.
    Add(DeviceId, DeviceInfo),
    Remove(DeviceId),
    Activity(PointerActivity),
    EngineReleaseAll,
    /// The lock state the engine was given: `None` is unknown.
    Locks(Option<bool>, Option<bool>),
    Tick,
    Reload(Features, Settings),
    Setting(Setting, SettingValue),
    // From the effects handler.
    LocksChanged(Option<Leds>, Leds),
    // From the observer: enabled, and how many records there were.
    Observed(bool, usize),
}

pub type Log = Arc<Mutex<Vec<Op>>>;

fn push(log: &Log, op: Op) {
    log.lock().unwrap().push(op);
}

pub struct FakeSink(pub Log);

impl Sink for FakeSink {
    fn key(&mut self, code: u16, value: i32) -> io::Result<()> {
        push(&self.0, Op::Key(code, value));
        Ok(())
    }
    fn pointer(&mut self, events: &[RawEvent]) -> io::Result<()> {
        push(&self.0, Op::Pointer(events.to_vec()));
        Ok(())
    }
    fn release_all(&mut self) -> io::Result<()> {
        push(&self.0, Op::ReleaseAll);
        Ok(())
    }
}

pub struct FakeSleeper(pub Log);

impl Sleeper for FakeSleeper {
    fn sleep(&mut self, d: Duration) {
        push(&self.0, Op::Sleep(d));
    }
}

/// What opening an event node does in the fake backend.
#[derive(Clone, Copy, Debug)]
pub enum Outcome {
    Ok,
    Busy,
    Permission,
    Gone,
    Refused,
    /// udev has not finished with the node: the next readiness check says
    /// so, and opening is not tried.
    Unsettled,
    /// A keyboard with a key or button down: opened held, with the next
    /// serial (`Opened::Held`).
    Held,
}

pub struct FakeBackend {
    pub log: Log,
    pub devices: Arc<Mutex<Vec<(String, DeviceFacts)>>>,
    /// Outcomes per event, used first to last; then `Ok`.
    pub outcomes: Arc<Mutex<HashMap<String, Vec<Outcome>>>>,
    pub leds: Option<Leds>,
    /// LED states per event, used instead of `leds` where there is one.
    pub led_states: LedStates,
    /// The last `Opened::Held` serial handed out.
    pub serial: u64,
}

pub type LedStates = Arc<Mutex<HashMap<String, Leds>>>;

impl Backend for FakeBackend {
    fn list(&mut self) -> io::Result<Vec<String>> {
        Ok(self
            .devices
            .lock()
            .unwrap()
            .iter()
            .map(|(e, _)| e.clone())
            .collect())
    }
    fn facts(&mut self, event: &str) -> io::Result<DeviceFacts> {
        let devices = self.devices.lock().unwrap();
        let found = devices.iter().find(|(e, _)| e == event);
        found
            .map(|(_, f)| f.clone())
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
    fn open(&mut self, event: &str, dev: DeviceId, kind: Kind) -> Result<Opened, OpenError> {
        push(&self.log, Op::Open(event.into(), dev, kind));
        let mut outcomes = self.outcomes.lock().unwrap();
        let queue = outcomes.entry(event.to_owned()).or_default();
        let outcome = if queue.is_empty() {
            Outcome::Ok
        } else {
            queue.remove(0)
        };
        match outcome {
            Outcome::Ok => {
                let leds = self.led_states.lock().unwrap().get(event).copied();
                Ok(Opened::Ready(
                    matches!(kind, Kind::Keyboard { .. })
                        .then_some(leds.or(self.leds))
                        .flatten(),
                ))
            }
            Outcome::Held => {
                assert!(
                    matches!(kind, Kind::Keyboard { .. }),
                    "{event}: a pointer is never held"
                );
                self.serial += 1;
                Ok(Opened::Held {
                    serial: self.serial,
                })
            }
            Outcome::Busy => Err(OpenError::Busy),
            Outcome::Permission => Err(OpenError::Permission(
                io::ErrorKind::PermissionDenied.into(),
            )),
            Outcome::Gone => Err(OpenError::Gone(io::ErrorKind::NotFound.into())),
            Outcome::Refused => Err(OpenError::Refused(event.into())),
            Outcome::Unsettled => panic!("{event}: opened before udev had finished with it"),
        }
    }
    fn ready(&mut self, event: &str) -> bool {
        let mut outcomes = self.outcomes.lock().unwrap();
        let queue = outcomes.entry(event.to_owned()).or_default();
        if matches!(queue.first(), Some(Outcome::Unsettled)) {
            queue.remove(0);
            return false;
        }
        true
    }
    fn close(&mut self, dev: DeviceId) {
        push(&self.log, Op::Close(dev));
    }
    fn set_leds(&mut self, dev: DeviceId, leds: Leds) {
        push(&self.log, Op::Leds(dev, leds));
    }
}

pub struct FakeObserver(pub Log);

impl<R> Observer<R> for FakeObserver {
    fn observe(&mut self, _engine: &mut R, records: &[Record], enabled: bool) {
        push(&self.0, Op::Observed(enabled, records.len()));
    }
}

pub struct FakeEffects(pub Log);

impl Effects for FakeEffects {
    fn run(&mut self, effect: Effect, context: &mut dyn FnMut() -> String) {
        push(&self.0, Op::Effect(effect, context()));
    }
    fn locks_changed(&mut self, before: Option<Leds>, after: Leds) {
        push(&self.0, Op::LocksChanged(before, after));
    }
}
