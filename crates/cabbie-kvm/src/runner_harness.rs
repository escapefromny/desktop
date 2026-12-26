//! Drives the runner tick by tick against fixture proc trees and logs.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use std::time::Duration;

use super::*;
use crate::clock::FixedClock;
use crate::fixtures::{self, Fixture, zone};
use crate::focus::FocusChange;
use crate::testutil::Scratch;

pub(crate) struct Harness {
    pub s: Scratch,
    pub runner: Runner,
    pub focus: ScreenFocus,
    changes: Receiver<FocusChange>,
    events: Receiver<WatchEvent>,
    _wake: Receiver<Msg>,
}

impl Harness {
    pub fn new(tag: &str) -> Self {
        let s = Scratch::new(tag);
        fs::create_dir_all(s.join("proc")).unwrap();
        fs::create_dir_all(s.join("home")).unwrap();
        let config = WatcherConfig {
            proc_root: s.join("proc"),
            home: s.join("home"),
            root: s.join("root"),
            clock: Arc::new(FixedClock::at(fixtures::NOW)),
            time_zone: zone(),
            rescan_interval: Duration::from_secs(1),
        };
        let (focus, changes) = ScreenFocus::new();
        let (events_tx, events) = mpsc::channel();
        let (wake, wake_rx) = mpsc::channel();
        let runner = Runner::new(config, focus.clone(), events_tx, wake);
        Harness {
            s,
            runner,
            focus,
            changes,
            events,
            _wake: wake_rx,
        }
    }

    /// Where `f`'s log lives in this fixture tree.
    pub fn log_path(&self, f: &Fixture, pid: u32) -> PathBuf {
        match f.home_log {
            Some(rel) => self.s.join(&format!("home/{rel}")),
            None => self.s.join(&format!("logs/{pid}.log")),
        }
    }

    /// Starts `f`'s process with `argv`, writing `log` where it logs.
    pub fn start(&self, f: &Fixture, pid: u32, argv: &[&str], log: &str) -> PathBuf {
        let path = self.log_path(f, pid);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, log).unwrap();
        let mut argv = argv.to_vec();
        let arg = path.to_str().unwrap().to_owned();
        if f.home_log.is_none() {
            argv.extend(["--log", &arg]);
        }
        self.s.process("proc", pid, &argv);
        path
    }

    pub fn tick(&mut self) {
        self.runner.tick();
    }

    pub fn poll(&mut self) {
        self.runner.poll();
    }

    pub fn changes(&self) -> Vec<(bool, FocusSource)> {
        self.changes
            .try_iter()
            .map(|c| (c.has_focus, c.source))
            .collect()
    }

    pub fn events(&self) -> Vec<WatchEvent> {
        self.events.try_iter().collect()
    }
}

pub fn append(path: &Path, text: &str) {
    OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
}

pub fn following(f: &Fixture, pid: u32, log: &Path) -> WatchEvent {
    WatchEvent::Following {
        product: f.product,
        pid,
        log: log.to_path_buf(),
    }
}
