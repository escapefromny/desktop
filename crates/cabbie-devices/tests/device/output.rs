//! A reader for cabbie's output devices in device tests: opened through
//! the same guard as everything else, under the output's test prefix. The
//! same reader on a source device, without a grab, stands in for the
//! desktop (libinput), which reads every keyboard that way.

use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::SystemTime;

use cabbie_devices::linux::open::open;
use cabbie_devices::linux::sysfs::{self, Roots};
use cabbie_devices::{Mode, TestPrefix};
use evdev::Device;

use crate::support::{EV_KEY, EV_REL, SourceDevice, TIMEOUT, eventually};

/// One event as the tests compare them: type, code, value.
pub type Ev = (u16, u16, i32);

/// What was read: the events, and the kernel's timestamp of each.
#[derive(Default)]
struct Read {
    events: Vec<Ev>,
    times: Vec<SystemTime>,
}

type Seen = Arc<(Mutex<Read>, Condvar)>;

/// Events read from one of cabbie's outputs, collected on a thread until
/// the output goes away.
#[derive(Clone)]
pub struct OutputReader {
    seen: Seen,
}

impl OutputReader {
    /// Reads cabbie's output `which` (`keyboard` or `pointer`).
    pub fn open(prefix: &TestPrefix, which: &str) -> OutputReader {
        let name = format!("{} output {which}", prefix.as_str());
        let mode = Mode::Test(TestPrefix::new(&format!("{} output", prefix.as_str())).unwrap());
        let roots = Roots::default();
        let mut found = None;
        assert!(
            eventually(|| {
                found = sysfs::event_nodes(&roots)
                    .unwrap()
                    .into_iter()
                    .find(|e| sysfs::read_name(&roots, e).is_ok_and(|n| n == name));
                found.is_some()
            }),
            "no output named {name:?}"
        );
        let event = found.unwrap();
        let mut device = None;
        assert!(eventually(|| {
            device = open(&roots, &event, &mode, false).ok();
            device.is_some()
        }));
        Self::spawn(device.unwrap())
    }

    /// Reads `source`, a test's own device, without a grab, as the desktop
    /// does: it sees what reaches the desktop.
    pub fn desktop(prefix: &TestPrefix, source: &SourceDevice) -> OutputReader {
        let mode = Mode::Test(prefix.clone());
        let device = open(&Roots::default(), &source.event, &mode, false).unwrap();
        Self::spawn(device)
    }

    fn spawn(mut device: Device) -> OutputReader {
        let seen: Seen = Arc::default();
        let sink = seen.clone();
        thread::spawn(move || {
            while let Ok(events) = device.fetch_events() {
                let (lock, cv) = &*sink;
                let mut read = lock.lock().unwrap();
                for e in events.filter(|e| matches!(e.event_type().0, EV_KEY | EV_REL)) {
                    read.events.push((e.event_type().0, e.code(), e.value()));
                    read.times.push(e.timestamp());
                }
                cv.notify_all();
            }
        });
        OutputReader { seen }
    }

    /// Waits until the events seen so far satisfy `pred`; returns them.
    pub fn wait_for(&self, pred: impl Fn(&[(u16, u16, i32)]) -> bool) -> Vec<(u16, u16, i32)> {
        let (lock, cv) = &*self.seen;
        let guard = lock.lock().unwrap();
        let (guard, timeout) = cv
            .wait_timeout_while(guard, TIMEOUT, |r| !pred(&r.events))
            .unwrap();
        assert!(!timeout.timed_out(), "timed out; saw {:?}", guard.events);
        guard.events.clone()
    }

    /// Waits until exactly `want` has been seen, and checks nothing more is.
    pub fn expect(&self, want: &[(u16, u16, i32)]) {
        let got = self.wait_for(|v| v.len() >= want.len());
        assert_eq!(got, want);
    }

    /// Everything seen so far.
    pub fn seen(&self) -> Vec<(u16, u16, i32)> {
        self.seen.0.lock().unwrap().events.clone()
    }

    /// When the kernel stamped the first `ev` seen, if it was seen.
    pub fn time_of(&self, ev: Ev) -> Option<SystemTime> {
        let read = self.seen.0.lock().unwrap();
        let i = read.events.iter().position(|&e| e == ev)?;
        Some(read.times[i])
    }

    /// Forgets everything seen so far.
    pub fn clear(&self) {
        let mut read = self.seen.0.lock().unwrap();
        read.events.clear();
        read.times.clear();
    }
}
