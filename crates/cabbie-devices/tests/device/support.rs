//! Helpers for device tests: `cabbie-test*` source devices made through
//! uinput, cabbie itself running in test mode, and the leftover check. The
//! source devices are in `source.rs` and the reader for cabbie's output
//! devices in `output.rs`, both re-exported here.
//!
//! Every device opened here goes through `cabbie_devices::linux::open`,
//! the same guard cabbie uses, under a test prefix: nothing else can be
//! opened. Every helper cleans up on drop, so a failing test still destroys
//! its devices and stops its cabbie.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cabbie_config::{Config, Source as ConfigSource, Sources};
use cabbie_devices::daemon::{Control, Event, Record};
use cabbie_devices::linux::open::{OpenError, open};
use cabbie_devices::linux::sysfs::Roots;
use cabbie_devices::serve::{Serve, ServeError, ServeEvent, serve};
use cabbie_devices::{Mode, TestPrefix};

pub use crate::output::OutputReader;
pub use crate::source::SourceDevice;

pub const TIMEOUT: Duration = Duration::from_secs(10);
pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;
pub const BTN_LEFT: u16 = 0x110;
pub const EV_MSC: u16 = 4;
pub const MSC_SCAN: u16 = 4;

/// Polls `f` every 10 ms until it holds or [`TIMEOUT`] passes.
pub fn eventually(mut f: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if f() {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// A test's own prefix: `cabbie-test-<pid>-<tag>`.
pub fn prefix(tag: &str) -> TestPrefix {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    TestPrefix::new(&format!("cabbie-test-{}-{n}{tag}", std::process::id())).unwrap()
}

/// Asserts that no input device under `prefix` exists any more.
pub fn assert_no_leftovers(prefix: &TestPrefix) {
    let devices = std::fs::read_to_string("/proc/bus/input/devices").unwrap();
    let needle = format!("N: Name=\"{}", prefix.as_str());
    let left: Vec<&str> = devices.lines().filter(|l| l.starts_with(&needle)).collect();
    assert!(left.is_empty(), "devices left behind: {left:?}");
}

/// Reports whether someone holds a grab on `source`, by trying to grab it
/// (and letting go at once).
pub fn grabbed(prefix: &TestPrefix, source: &SourceDevice) -> bool {
    match open(
        &Roots::default(),
        &source.event,
        &Mode::Test(prefix.clone()),
        true,
    ) {
        Ok(_) => false,
        Err(OpenError::Busy) => true,
        Err(e) => panic!("probing {}: {e}", source.name),
    }
}

/// cabbie, serving in test mode on its own thread. Shut down on drop.
pub struct Cabbie {
    pub tx: Sender<ServeEvent>,
    thread: Option<JoinHandle<Result<String, ServeError>>>,
    pub prefix: TestPrefix,
}

/// A config whose `settings.toml` is `toml`.
pub fn config(toml: &str) -> Config {
    let sources = Sources {
        settings: Some(ConfigSource::new("settings.toml", toml)),
        ..Sources::default()
    };
    Config::from_sources(&sources).unwrap()
}

impl Cabbie {
    /// Starts cabbie with every `<prefix> <name>` device included and the
    /// throttle at its 1 ms floor, and waits until it has opened what is
    /// there. `on_stopped` runs after the shutdown release, while the
    /// outputs still exist.
    pub fn start(prefix: &TestPrefix, on_stopped: Option<Box<dyn FnOnce() + Send>>) -> Cabbie {
        Self::start_with(prefix, "", on_stopped)
    }

    /// [`Cabbie::start`], with `extra` appended to its `settings.toml`.
    pub fn start_with(
        prefix: &TestPrefix,
        extra: &str,
        on_stopped: Option<Box<dyn FnOnce() + Send>>,
    ) -> Cabbie {
        let mut opts = Self::options(prefix, extra);
        opts.on_stopped = on_stopped;
        Self::serve(prefix, opts)
    }

    /// What [`Cabbie::start_with`] serves.
    pub fn options(prefix: &TestPrefix, extra: &str) -> Serve {
        let p = prefix.as_str();
        let toml = format!(
            "[throttle]\npre_ms = 0\npost_ms = 0\n[devices]\ninclude = [\"{p} kbd\", \"{p} kbd2\", \"{p} combo\", \"{p} mouse\"]\n{extra}"
        );
        Serve::new(Arc::new(config(&toml)), Mode::Test(prefix.clone()))
    }

    pub fn serve(prefix: &TestPrefix, opts: Serve) -> Cabbie {
        Self::spawn(prefix, opts, mpsc::channel(), false)
    }

    /// [`Cabbie::serve`] on the channel `tx`/`rx`, with the daemon's
    /// thread holding stderr locked for its whole run if `hold_stderr` is
    /// set (`child.rs`).
    pub fn spawn(
        prefix: &TestPrefix,
        mut opts: Serve,
        (tx, rx): (Sender<ServeEvent>, Receiver<ServeEvent>),
        hold_stderr: bool,
    ) -> Cabbie {
        let (ready_tx, ready_rx) = mpsc::channel();
        opts.on_started = Some(Box::new(move || ready_tx.send(()).unwrap()));
        let daemon_tx = tx.clone();
        let thread = thread::spawn(move || {
            let _stderr = hold_stderr.then(|| std::io::stderr().lock());
            serve(opts, daemon_tx, rx)
        });
        let cabbie = Cabbie {
            tx,
            thread: Some(thread),
            prefix: prefix.clone(),
        };
        if ready_rx.recv_timeout(TIMEOUT).is_err() {
            let mut cabbie = cabbie;
            let result = cabbie.thread.take().unwrap().join().unwrap();
            panic!("cabbie did not start: {result:?}");
        }
        cabbie
    }

    pub fn control(&self, c: Control<cabbie_devices::daemon::EngineRemapper>) {
        self.tx.send(Event::Control(c)).unwrap();
    }

    /// The device records under this test's prefix, and every other one.
    pub fn records(&self) -> (Vec<Record>, Vec<Record>) {
        let (tx, rx) = mpsc::channel();
        self.control(Control::Inspect(Box::new(move |records, _| {
            tx.send(records.to_vec()).unwrap();
        })));
        let all = rx.recv_timeout(TIMEOUT).unwrap();
        all.into_iter()
            .partition(|r| r.facts.name.starts_with(self.prefix.as_str()))
    }

    /// The state of the record for `source`, if there is one.
    pub fn state(&self, source: &SourceDevice) -> Option<cabbie_devices::daemon::DeviceState> {
        let (ours, _) = self.records();
        ours.into_iter()
            .find(|r| r.event == source.event)
            .map(|r| r.state)
    }

    /// Waits for cabbie's thread to end on its own, and returns how it
    /// ended: `Err` if it panicked.
    pub fn join(mut self) -> thread::Result<Result<String, ServeError>> {
        self.thread.take().unwrap().join()
    }

    /// Shuts cabbie down and returns why it stopped.
    pub fn stop(mut self) -> Result<String, ServeError> {
        self.control(Control::Shutdown("test".into()));
        self.thread.take().unwrap().join().unwrap()
    }
}

impl Drop for Cabbie {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = self
                .tx
                .send(Event::Control(Control::Shutdown("test cleanup".into())));
            let _ = t.join();
        }
    }
}
