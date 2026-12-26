//! A session over a private bus and a real daemon on fake I/O: the
//! D-Bus service, runtime.toml, reload, notifications and the KVM watcher
//! as `cabbie serve` wires them, with keys typed through the daemon's
//! channel and the output read back.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cabbie_core::DeviceId;
use cabbie_core::env::Environment;
use cabbie_dbus::Status;
use cabbie_dbus::status::Dict;
use cabbie_devices::daemon::{Control, DeviceMsg, Event, Record};
use cabbie_devices::facts::DeviceFacts;
use cabbie_devices::serve::{Io, ServeEvent, serve_with};
use cabbie_kvm::WatcherConfig;
use zbus::blocking::Connection;

use super::bus::{Dir, PrivateBus};
use super::fakes::{FakeBackend, FakeSink, NoSleep, Notifications, Seen};
use super::signals::{Signals, TIMEOUT};
use crate::session::{Env, Session};

/// How a rig starts.
#[derive(Default)]
pub struct Options {
    /// `settings.toml`; `[screen_focus] watch` defaults to off here.
    pub settings: Option<String>,
    /// Extra files in the config tree, as (relative path, text).
    pub files: Vec<(String, String)>,
    pub devices: Vec<(String, DeviceFacts)>,
    /// `runtime.toml` before the start.
    pub runtime: Option<String>,
    /// Make `runtime.toml` a directory: unreadable and unwritable.
    pub runtime_is_dir: bool,
    pub kvm: Option<WatcherConfig>,
    /// Start with nothing owning `org.freedesktop.IBus` on the bus. By
    /// default a fake IBus owns it, as `ibus-daemon` does in a session.
    pub no_ibus: bool,
    /// The environment `cabbie serve` detected; unknown by default.
    pub environment: Environment,
}

pub struct Rig {
    pub dir: Dir,
    pub seen: Seen,
    pub notes: Notifications,
    pub tx: Sender<ServeEvent>,
    pub client: Connection,
    pub signals: Signals,
    pub log: Arc<Mutex<Vec<String>>>,
    session: Option<Session>,
    daemon: Option<JoinHandle<String>>,
    _notes: Connection,
    /// The fake IBus's connection, while it owns the name.
    pub ibus: Option<Connection>,
    pub bus: PrivateBus,
}

pub const SETTINGS: &str = "[screen_focus]\nwatch = false\n";

/// The env for a test tree in `dir` on `bus`, and its log.
pub fn env(dir: &Dir, bus: &PrivateBus) -> (Env, Arc<Mutex<Vec<String>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let mut kvm = WatcherConfig::new(dir.join("home"));
    kvm.proc_root = dir.join("proc");
    std::fs::create_dir_all(&kvm.proc_root).unwrap();
    let env = Env {
        roots: vec![dir.join("keys")],
        bus: bus.bus(),
        runtime: dir.join("state/cabbie/runtime.toml"),
        kvm,
        debounce: Duration::from_millis(20),
        log: Arc::new(move |line: &str| sink.lock().unwrap().push(line.to_owned())),
        environment: Environment::default(),
    };
    (env, log)
}

impl Rig {
    pub fn start(opts: Options) -> Rig {
        let bus = PrivateBus::start();
        let (notes, notes_conn) = Notifications::serve(&bus);
        let dir = Dir::new("rig");
        let settings = opts.settings.unwrap_or_else(|| SETTINGS.to_owned());
        dir.write("keys/settings.toml", &settings);
        for (rel, text) in &opts.files {
            dir.write(&format!("keys/{rel}"), text);
        }
        let runtime = dir.join("state/cabbie/runtime.toml");
        if opts.runtime_is_dir {
            std::fs::create_dir_all(&runtime).unwrap();
        } else if let Some(text) = &opts.runtime {
            dir.write("state/cabbie/runtime.toml", text);
        }
        let (mut env, log) = env(&dir, &bus);
        if let Some(kvm) = opts.kvm {
            env.kvm = kvm;
        }
        env.environment = opts.environment;
        let ibus = (!opts.no_ibus).then(|| super::ibus::own(&bus));
        let client = bus.connect();
        let signals = Signals::listen(&bus);
        let (tx, rx) = mpsc::channel();
        let (session, mut serve) = Session::start(env, &tx).expect("the session starts");
        let seen = Seen::default();
        let (devices, daemon_seen) = (opts.devices, seen.clone());
        let (ready, started) = mpsc::channel();
        serve.on_started = Some(Box::new(move || ready.send(()).unwrap()));
        let daemon = thread::spawn(move || {
            let io = Io {
                sink: Box::new(FakeSink(daemon_seen.clone())),
                sleeper: Box::new(NoSleep),
                backend: Box::new(FakeBackend {
                    devices,
                    seen: daemon_seen,
                }),
            };
            serve_with(serve, io, &rx).unwrap()
        });
        started.recv_timeout(TIMEOUT).expect("the daemon starts");
        let mut rig = Rig {
            dir,
            seen,
            notes,
            tx,
            client,
            signals,
            log,
            session: Some(session),
            daemon: Some(daemon),
            _notes: notes_conn,
            ibus,
            bus,
        };
        rig.settle();
        rig
    }

    fn session(&self) -> &Session {
        self.session.as_ref().unwrap()
    }

    /// Waits until the daemon is idle and every signal it caused has
    /// arrived, so the next count sees only what comes after.
    pub fn settle(&mut self) {
        self.session().settle(&self.tx);
        let conn = self.session().service().connection().clone();
        self.signals.count_via(&conn, || ());
    }

    /// Runs `action` (method calls or key events), lets the daemon and the
    /// announcer finish, then returns how many `StatusChanged` it caused:
    /// signals from before it are drained first.
    pub fn count(&mut self, action: impl FnOnce(&Rig)) -> usize {
        self.settle();
        action(self);
        self.session().settle(&self.tx);
        let conn = self.session().service().connection().clone();
        self.signals.count_via(&conn, || ())
    }

    pub fn call<B>(&self, method: &str, body: &B) -> zbus::Result<zbus::Message>
    where
        B: serde_like::Body,
    {
        body.call(&self.client, method)
    }

    pub fn dict(&self) -> Dict {
        let reply = self.call("Status", &()).unwrap();
        reply.body().deserialize::<Dict>().unwrap()
    }

    pub fn status(&self) -> Status {
        Status::from_dict(&self.dict()).unwrap()
    }

    /// Sends a key event from `dev` to the daemon, as a reader thread does.
    pub fn key(&self, dev: DeviceId, code: u16, value: i32) {
        let msg = DeviceMsg::Key { dev, code, value };
        self.tx.send(Event::Device(msg)).unwrap();
    }

    pub fn records(&self) -> Vec<Record> {
        let (tx, rx) = mpsc::channel();
        let look = Control::Inspect(Box::new(move |r: &[Record], _| {
            tx.send(r.to_vec()).unwrap();
        }));
        self.tx.send(Event::Control(look)).unwrap();
        rx.recv_timeout(TIMEOUT).unwrap()
    }

    pub fn id(&self, event: &str) -> DeviceId {
        let records = self.records();
        records.iter().find(|r| r.event == event).unwrap().id
    }

    pub fn logged(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// Stops the daemon and the session; returns why the daemon stopped.
    pub fn stop(mut self) -> String {
        self.shutdown()
    }

    fn shutdown(&mut self) -> String {
        let Some(daemon) = self.daemon.take() else {
            return String::new();
        };
        let _ = self
            .tx
            .send(Event::Control(Control::Shutdown("test".into())));
        let why = daemon.join().unwrap();
        if let Some(s) = self.session.take() {
            s.stop();
        }
        why
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Method bodies the rig can send, without naming serde in this crate.
pub mod serde_like {
    use cabbie_dbus::{BUS_NAME, INTERFACE, OBJECT_PATH};
    use zbus::blocking::Connection;
    use zbus::zvariant::Value;

    pub trait Body {
        fn call(&self, conn: &Connection, method: &str) -> zbus::Result<zbus::Message>;
    }

    macro_rules! body {
        ($($t:ty),*) => {$(
            impl Body for $t {
                fn call(&self, conn: &Connection, method: &str) -> zbus::Result<zbus::Message> {
                    conn.call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), method, self)
                }
            }
        )*};
    }

    body!(
        (),
        (bool,),
        (&str, bool),
        (&str, Value<'_>),
        (&str, &str, &str),
        (&str, &str, Vec<&str>)
    );
}
