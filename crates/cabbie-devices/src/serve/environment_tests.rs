//! `serve_with` hands the engine the environment it was given before the
//! daemon handles anything.

use std::sync::mpsc;

use cabbie_core::{DeviceId, OutEvent};

use super::*;
use crate::daemon::{Control, Leds, Opened, RawEvent};
use crate::facts::DeviceFacts;
use crate::fixtures;
use crate::linux::open::OpenError;
use crate::linux::translate::Kind;

struct NullSink;

impl Sink for NullSink {
    fn key(&mut self, _code: u16, _value: i32) -> io::Result<()> {
        Ok(())
    }
    fn pointer(&mut self, _events: &[RawEvent]) -> io::Result<()> {
        Ok(())
    }
    fn release_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct NoDevices;

impl Backend for NoDevices {
    fn list(&mut self) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }
    fn facts(&mut self, _event: &str) -> io::Result<DeviceFacts> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn open(&mut self, _event: &str, _dev: DeviceId, _kind: Kind) -> Result<Opened, OpenError> {
        unreachable!("no devices")
    }
    fn close(&mut self, _dev: DeviceId) {}
    fn set_leds(&mut self, _dev: DeviceId, _leds: Leds) {}
}

/// The engine's environment as the daemon's first event finds it.
fn served_with(environment: Option<Environment>) -> Environment {
    let io = Io {
        sink: Box::new(NullSink),
        sleeper: Box::new(ThreadSleeper),
        backend: Box::new(NoDevices),
    };
    let config = fixtures::config("");
    let mut opts = Serve::new(Arc::new(config), Mode::Normal);
    if let Some(environment) = environment {
        opts.environment = environment;
    }
    let (tx, rx) = mpsc::channel();
    let (seen_tx, seen) = mpsc::channel();
    let look = move |r: &mut EngineRemapper, _: &mut Vec<OutEvent>| {
        seen_tx.send(r.engine().environment().clone()).unwrap();
    };
    tx.send(Event::Control(Control::Run(Box::new(look))))
        .unwrap();
    tx.send(Event::Control(Control::Shutdown("test".into())))
        .unwrap();
    assert_eq!(serve_with(opts, io, &rx).unwrap(), "test");
    seen.recv().unwrap()
}

#[test]
fn the_engine_gets_the_environment_before_the_first_event() {
    let gnome = Environment {
        desktop: "gnome".into(),
        distro: "ubuntu".into(),
        desktop_version: Some(49),
    };
    assert_eq!(served_with(Some(gnome.clone())), gnome);
}

#[test]
fn serve_new_starts_with_an_unknown_environment() {
    let opts = Serve::new(Arc::new(fixtures::config("")), Mode::Normal);
    assert_eq!(opts.environment, Environment::default());
    assert!(format!("{opts:?}").contains("environment"));
    assert_eq!(served_with(None), Environment::default());
}
