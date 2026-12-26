//! A daemon over the real engine (on a manual clock) and the fake parts,
//! for the glue between them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cabbie_config::{Source, Sources};
use cabbie_core::{Engine, ManualClock};

use super::*;

pub struct RealRig {
    pub daemon: Daemon<EngineRemapper>,
    pub log: Log,
    pub clock: Arc<ManualClock>,
}

impl RealRig {
    /// Starts a daemon over `devices` with `settings.toml` = `settings`,
    /// and drops what starting logged.
    pub fn start(devices: Vec<(&'static str, DeviceFacts)>, settings: &str) -> RealRig {
        Self::start_with(devices, Arc::new(fixtures::config(settings)))
    }

    /// [`RealRig::start`] with `settings.toml` = `settings` and one
    /// modmap file holding `modmaps`.
    pub fn start_with_modmaps(
        devices: Vec<(&'static str, DeviceFacts)>,
        settings: &str,
        modmaps: &str,
    ) -> RealRig {
        let sources = Sources {
            settings: Some(Source::new("settings.toml", settings)),
            modmaps: vec![Source::new("modmaps/m.toml", modmaps)],
            ..Sources::default()
        };
        let config = Config::from_sources(&sources).expect("test config is valid");
        Self::start_with(devices, Arc::new(config))
    }

    fn start_with(devices: Vec<(&'static str, DeviceFacts)>, config: Arc<Config>) -> RealRig {
        let log: Log = Arc::default();
        let devices = Arc::new(Mutex::new(
            devices
                .into_iter()
                .map(|(e, f)| (e.to_owned(), f))
                .collect(),
        ));
        let clock = Arc::new(ManualClock::new(Instant::now()));
        let parts = fake_parts(
            &log,
            &devices,
            &Arc::new(Mutex::new(HashMap::new())),
            None,
            &LedStates::default(),
        );
        let engine = EngineRemapper::new(Engine::new(config.clone(), clock.clone()));
        let mut daemon = Daemon::new(
            engine,
            parts,
            config.devices().clone(),
            *config.settings(),
            Mode::Normal,
        );
        daemon.start().unwrap();
        log.lock().unwrap().clear();
        RealRig { daemon, log, clock }
    }

    pub fn take(&self) -> Vec<Op> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }

    pub fn id(&self, event: &str) -> DeviceId {
        let r = self.daemon.records().iter().find(|r| r.event == event);
        r.unwrap().id
    }

    pub fn state(&self, event: &str) -> DeviceState {
        let r = self.daemon.records().iter().find(|r| r.event == event);
        r.unwrap().state.clone()
    }

    pub fn msg(&mut self, msg: DeviceMsg) {
        assert_eq!(self.daemon.handle(Event::Device(msg)), None);
    }

    pub fn control(&mut self, c: Control<EngineRemapper>) {
        assert_eq!(self.daemon.handle(Event::Control(c)), None);
    }

    /// Moves the clock on by `by` and runs what is due, as `run` does
    /// when its wait times out.
    pub fn advance(&mut self, by: Duration) {
        self.clock.advance(by);
        self.daemon.timers();
    }
}

/// The key events among `ops`, as (code, value).
pub fn keys(ops: &[Op]) -> Vec<(u16, i32)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Key(c, v) => Some((*c, *v)),
            _ => None,
        })
        .collect()
}

/// The keys `ops` leave down, starting from none.
pub fn left_down(ops: &[Op]) -> Vec<u16> {
    let mut down = Vec::new();
    for (code, value) in keys(ops) {
        match value {
            1 => down.push(code),
            0 => down.retain(|&c| c != code),
            _ => {}
        }
    }
    down
}
