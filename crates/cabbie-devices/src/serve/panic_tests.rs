//! A panic on the daemon thread (keys.md, Output: "SIGTERM, SIGINT and
//! panic all release them"): unwinding drops the outputs, which release
//! what they pressed, before the devices and their grabs.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use cabbie_core::DeviceId;

use super::*;
use crate::daemon::{Control, DeviceMsg, Leds, Opened, RawEvent};
use crate::facts::DeviceFacts;
use crate::fixtures;
use crate::linux::open::OpenError;
use crate::linux::translate::Kind;

type Log = Arc<Mutex<Vec<String>>>;

fn push(log: &Log, line: String) {
    log.lock().unwrap().push(line);
}

/// A sink that, like `Outputs`, releases what it pressed when dropped.
struct HoldingSink {
    log: Log,
    pressed: Vec<u16>,
}

impl Sink for HoldingSink {
    fn key(&mut self, code: u16, value: i32) -> io::Result<()> {
        push(&self.log, format!("key {code} {value}"));
        match value {
            1 => self.pressed.push(code),
            0 => self.pressed.retain(|&c| c != code),
            _ => {}
        }
        Ok(())
    }
    fn pointer(&mut self, _events: &[RawEvent]) -> io::Result<()> {
        Ok(())
    }
    fn release_all(&mut self) -> io::Result<()> {
        for code in std::mem::take(&mut self.pressed) {
            push(&self.log, format!("release {code}"));
        }
        Ok(())
    }
}

impl Drop for HoldingSink {
    fn drop(&mut self) {
        let _ = self.release_all();
        push(&self.log, "sink dropped".into());
    }
}

/// One keyboard. Dropping it is what lets go of every grab.
struct OneKeyboard(Log);

impl Backend for OneKeyboard {
    fn list(&mut self) -> io::Result<Vec<String>> {
        Ok(vec!["event3".into()])
    }
    fn facts(&mut self, _event: &str) -> io::Result<DeviceFacts> {
        Ok(fixtures::laptop_keyboard())
    }
    fn open(&mut self, event: &str, _dev: DeviceId, _kind: Kind) -> Result<Opened, OpenError> {
        push(&self.0, format!("open {event}"));
        Ok(Opened::Ready(None))
    }
    fn close(&mut self, _dev: DeviceId) {
        push(&self.0, "close".into());
    }
    fn set_leds(&mut self, _dev: DeviceId, _leds: Leds) {}
}

impl Drop for OneKeyboard {
    fn drop(&mut self) {
        push(&self.0, "backend dropped".into());
    }
}

#[test]
fn a_panic_in_the_loop_releases_held_keys_before_the_grabs_go() {
    let log: Log = Arc::default();
    let io = Io {
        sink: Box::new(HoldingSink {
            log: log.clone(),
            pressed: Vec::new(),
        }),
        sleeper: Box::new(ThreadSleeper),
        backend: Box::new(OneKeyboard(log.clone())),
    };
    let config = fixtures::config("[throttle]\npre_ms = 0\npost_ms = 0\n");
    let mut opts = Serve::new(Arc::new(config), Mode::Normal);
    let stopped = Arc::new(Mutex::new(false));
    let flag = stopped.clone();
    opts.on_stopped = Some(Box::new(move || *flag.lock().unwrap() = true));
    let (tx, rx) = mpsc::channel();
    tx.send(Event::Device(DeviceMsg::Key {
        dev: DeviceId(1),
        code: 30,
        value: 1,
    }))
    .unwrap();
    tx.send(Event::Control(Control::Run(Box::new(|_, _| {
        panic!("a panic on the daemon thread, on purpose")
    }))))
    .unwrap();
    let result = catch_unwind(AssertUnwindSafe(|| serve_with(opts, io, &rx)));
    assert!(result.is_err(), "the panic unwound out of serve_with");
    assert!(!*stopped.lock().unwrap(), "no orderly shutdown ran");
    assert_eq!(
        *log.lock().unwrap(),
        [
            "open event3",
            "key 30 1",
            "release 30",
            "sink dropped",
            "backend dropped"
        ]
    );
}
