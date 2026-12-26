//! A running service on a private bus, with a client, a signal counter
//! and a captured log.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use cabbie_dbus::runtime::RuntimeStore;
use cabbie_dbus::status::Dict;
use cabbie_dbus::{BUS_NAME, INTERFACE, Log, OBJECT_PATH, ServiceHandle, Status};
use zbus::blocking::Connection;
use zbus::zvariant::DynamicType;

use super::bus::Bus;
use super::fake::FakeControl;
use super::fixture::Fixture;
use super::signals::Signals;

#[derive(Debug)]
pub struct Harness {
    pub control: FakeControl,
    pub handle: ServiceHandle<FakeControl>,
    pub client: Connection,
    pub signals: Signals,
    pub logs: Arc<Mutex<Vec<String>>>,
    pub runtime_path: PathBuf,
    pub fixture: Fixture,
    pub bus: Bus,
}

pub fn capture() -> (Log, Arc<Mutex<Vec<String>>>) {
    let logs = Arc::new(Mutex::new(Vec::new()));
    let sink = logs.clone();
    let log: Log = Arc::new(move |line: &str| sink.lock().unwrap().push(line.to_owned()));
    (log, logs)
}

impl Harness {
    pub fn start(test: &str) -> Harness {
        Harness::start_with(test, FakeControl::default())
    }

    pub fn start_with(test: &str, control: FakeControl) -> Harness {
        let bus = Bus::start();
        let fixture = Fixture::new(test);
        let runtime_path = fixture.path("state/cabbie/runtime.toml");
        let (store, diag) = RuntimeStore::load(&runtime_path);
        assert_eq!(diag, None);
        let (log, logs) = capture();
        let handle = cabbie_dbus::serve(
            bus.builder(),
            control.clone(),
            Arc::new(Mutex::new(store)),
            log,
        )
        .expect("service starts");
        let signals = Signals::listen(&bus);
        Harness {
            control,
            handle,
            client: bus.connect(),
            signals,
            logs,
            runtime_path,
            fixture,
            bus,
        }
    }

    /// Calls `method` on the service; the error reply's D-Bus name on
    /// failure.
    pub fn call<B>(&self, method: &str, body: &B) -> Result<(), String>
    where
        B: zbus::export::serde::ser::Serialize + DynamicType,
    {
        self.client
            .call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), method, body)
            .map(drop)
            .map_err(|e| match e {
                zbus::Error::MethodError(name, _, _) => name.to_string(),
                e => panic!("{method} failed without an error reply: {e}"),
            })
    }

    /// Calls `method` and returns how many `StatusChanged` it caused; the
    /// call must succeed.
    pub fn signals_for<B>(&mut self, method: &str, body: &B) -> usize
    where
        B: zbus::export::serde::ser::Serialize + DynamicType,
    {
        let client = self.client.clone();
        let call = || {
            client
                .call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), method, body)
                .unwrap_or_else(|e| panic!("{method}: {e}"));
        };
        self.signals.count(call)
    }

    /// `Status()` as the raw dict.
    pub fn status_dict(&self) -> Dict {
        self.client
            .call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "Status", &())
            .unwrap()
            .body()
            .deserialize::<Dict>()
            .unwrap()
    }

    /// `Status()`, decoded.
    pub fn status(&self) -> Status {
        Status::from_dict(&self.status_dict()).unwrap()
    }

    pub fn logs(&self) -> Vec<String> {
        self.logs.lock().unwrap().clone()
    }
}
