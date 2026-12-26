//! A daemon over the fakes, with handles on what they record.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cabbie_config::Config;
use cabbie_core::DeviceId;

use super::*;

/// A daemon over fakes, and handles on what they record.
pub struct Rig {
    pub daemon: Daemon<FakeEngine>,
    pub log: Log,
    pub now: Arc<Mutex<Instant>>,
    pub devices: Arc<Mutex<Vec<(String, DeviceFacts)>>>,
    pub outcomes: Arc<Mutex<HashMap<String, Vec<Outcome>>>>,
    pub led_states: LedStates,
}

pub struct RigOptions {
    pub devices: Vec<(&'static str, DeviceFacts)>,
    pub settings: &'static str,
    pub mode: Mode,
    pub leds: Option<Leds>,
}

impl Default for RigOptions {
    fn default() -> Self {
        RigOptions {
            devices: Vec::new(),
            settings: "",
            mode: Mode::Normal,
            leds: None,
        }
    }
}

impl Rig {
    pub fn new(opts: RigOptions) -> Rig {
        let log: Log = Arc::default();
        let now = Arc::new(Mutex::new(Instant::now()));
        let devices = Arc::new(Mutex::new(
            opts.devices
                .into_iter()
                .map(|(e, f)| (e.to_owned(), f))
                .collect(),
        ));
        let outcomes: Arc<Mutex<HashMap<String, Vec<Outcome>>>> = Arc::default();
        let config: Config = fixtures::config(opts.settings);
        let led_states = LedStates::default();
        let parts = fake_parts(&log, &devices, &outcomes, opts.leds, &led_states);
        let mut engine = FakeEngine::new(log.clone(), now.clone());
        engine.throttle = config.throttle();
        let daemon = Daemon::new(
            engine,
            parts,
            config.devices().clone(),
            *config.settings(),
            opts.mode,
        );
        Rig {
            daemon,
            log,
            now,
            devices,
            outcomes,
            led_states,
        }
    }

    /// Takes everything logged so far.
    pub fn take(&self) -> Vec<Op> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }

    pub fn outcome(&self, event: &str, outcomes: &[Outcome]) {
        self.outcomes
            .lock()
            .unwrap()
            .insert(event.to_owned(), outcomes.to_vec());
    }

    pub fn plug(&self, event: &str, facts: DeviceFacts) {
        self.devices.lock().unwrap().push((event.to_owned(), facts));
    }

    pub fn unplug(&self, event: &str) {
        self.devices.lock().unwrap().retain(|(e, _)| e != event);
    }

    pub fn advance(&self, by: Duration) {
        *self.now.lock().unwrap() += by;
    }

    pub fn msg(&mut self, msg: DeviceMsg) -> Option<String> {
        self.daemon.handle(Event::Device(msg))
    }

    pub fn control(&mut self, c: Control<FakeEngine>) -> Option<String> {
        self.daemon.handle(Event::Control(c))
    }

    pub fn state(&self, event: &str) -> Option<DeviceState> {
        let r = self.daemon.records().iter().find(|r| r.event == event)?;
        Some(r.state.clone())
    }

    pub fn id(&self, event: &str) -> DeviceId {
        self.daemon
            .records()
            .iter()
            .find(|r| r.event == event)
            .unwrap()
            .id
    }
}

/// Every part over fakes that log to `log`.
pub fn fake_parts(
    log: &Log,
    devices: &Arc<Mutex<Vec<(String, DeviceFacts)>>>,
    outcomes: &Arc<Mutex<HashMap<String, Vec<Outcome>>>>,
    leds: Option<Leds>,
    led_states: &LedStates,
) -> Parts {
    Parts {
        sink: Box::new(FakeSink(log.clone())),
        sleeper: Box::new(FakeSleeper(log.clone())),
        backend: Box::new(FakeBackend {
            log: log.clone(),
            devices: devices.clone(),
            outcomes: outcomes.clone(),
            leds,
            led_states: led_states.clone(),
            serial: 0,
        }),
        effects: Box::new(FakeEffects(log.clone())),
    }
}

/// A key message.
pub fn k(dev: DeviceId, name: &str, value: i32) -> DeviceMsg {
    DeviceMsg::Key {
        dev,
        code: key(name).code(),
        value,
    }
}
