//! The daemon's state and device lifecycle: adding, opening, removing,
//! enabling and disabling.

use std::fmt;
use std::io;
use std::time::Duration;

use cabbie_config::{DeviceRules, Settings};
use cabbie_core::pacing;
use cabbie_core::{DeviceId, OutEvent};

use crate::daemon::buttons::Forwarded;
use crate::daemon::{
    Backend, DeviceState, Effects, Leds, Observer, Record, Remapper, Sink, Sleeper,
};
use crate::mode::Mode;

/// How long to wait before retrying a fresh node that is not readable yet.
pub const RETRY_INTERVAL: Duration = Duration::from_millis(100);

/// How many times a fresh node is tried before giving up (3 s in all).
pub const MAX_ATTEMPTS: u32 = 30;

/// Why `serve` could not start.
#[derive(Debug)]
pub enum StartError {
    /// `/dev/input` could not be listed.
    List(io::Error),
    /// A device cabbie must open is not accessible.
    Permission { node: String, name: String },
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::List(e) => write!(f, "cannot list /dev/input: {e}"),
            StartError::Permission { node, name } => write!(
                f,
                "no permission to open {node} ({name}). Add your user to the `input` group \
                 (then log in again), and install cabbie's udev rule \
                 /etc/udev/rules.d/70-cabbie-input.rules (`sh install/install.sh install --with-keys`); `cabbie doctor` \
                 checks both"
            ),
        }
    }
}

impl std::error::Error for StartError {}

/// The parts a daemon is built from.
#[allow(missing_debug_implementations)]
pub struct Parts {
    pub sink: Box<dyn Sink>,
    pub sleeper: Box<dyn Sleeper>,
    pub backend: Box<dyn Backend>,
    pub effects: Box<dyn Effects>,
}

/// The daemon. See the [module docs](super).
pub struct Daemon<R> {
    pub(super) engine: R,
    pub(super) parts: Parts,
    pub(super) rules: DeviceRules,
    pub(super) settings: Settings,
    pub(super) mode: Mode,
    pub(super) records: Vec<Record>,
    pub(super) next_id: u32,
    pub(super) enabled: bool,
    pub(super) locks: Option<Leds>,
    /// Which locks are known (numlock, capslock): seeded from a keyboard
    /// that has the lock's LED. `locks` holds a placeholder for the other.
    pub(super) known: (bool, bool),
    pub(super) out: Vec<OutEvent>,
    /// Reused by pacing, so passthrough output does not allocate.
    pub(super) steps: Vec<pacing::Step>,
    pub(super) starting: bool,
    pub(super) observer: Option<Box<dyn Observer<R>>>,
    /// The keyboard the last key press came from, so a switch to another
    /// is observed.
    pub(super) key_device: Option<DeviceId>,
    /// The buttons forwarded for each grabbed combo receiver and not
    /// released.
    pub(super) forwarded: Forwarded,
}

impl<R> fmt::Debug for Daemon<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Daemon")
            .field("records", &self.records)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

impl<R: Remapper> Daemon<R> {
    pub fn new(
        engine: R,
        parts: Parts,
        rules: DeviceRules,
        settings: Settings,
        mode: Mode,
    ) -> Self {
        Daemon {
            engine,
            parts,
            rules,
            settings,
            mode,
            records: Vec::new(),
            next_id: 1,
            enabled: true,
            locks: None,
            known: (false, false),
            out: Vec::with_capacity(64),
            steps: Vec::with_capacity(64),
            starting: false,
            observer: None,
            key_device: None,
            forwarded: Vec::new(),
        }
    }

    pub fn engine(&self) -> &R {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut R {
        &mut self.engine
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Classifies every device there is and opens the ones to grab or
    /// watch. Fails if `/dev/input` cannot be listed or a device to open
    /// is not accessible; with no keyboards it succeeds and waits.
    pub fn start(&mut self) -> Result<(), StartError> {
        let events = self.parts.backend.list().map_err(StartError::List)?;
        self.starting = true;
        let result = events.iter().try_for_each(|e| self.add(e));
        self.starting = false;
        result?;
        let count = |s: DeviceState| self.records.iter().filter(|r| r.state == s).count();
        let (keyboards, pointers) = (count(DeviceState::Grabbed), count(DeviceState::Watched));
        log::info!("{keyboards} keyboard(s) grabbed, {pointers} pointer(s) watched");
        let held = self.awaiting_release();
        if held > 0 {
            log::info!("{held} keyboard(s) to grab once their keys are released");
        }
        if keyboards == 0 && held == 0 {
            log::info!("no keyboards found; waiting for one to be plugged in");
        }
        self.observe();
        Ok(())
    }

    /// `SetEnabled`.
    pub fn set_enabled(&mut self, on: bool) {
        if on == self.enabled {
            return;
        }
        self.enabled = on;
        if on {
            for i in 0..self.records.len() {
                if self.records[i].state == DeviceState::Disabled {
                    // Permission problems were settled at start.
                    let _ = self.open(i);
                }
            }
            log::info!("enabled");
        } else {
            self.release_engine();
            for i in 0..self.records.len() {
                // A keyboard awaiting release is not grabbed; its reader
                // stops.
                if matches!(
                    self.records[i].state,
                    DeviceState::Grabbed | DeviceState::AwaitingRelease { .. }
                ) {
                    self.close(i);
                    self.records[i].state = DeviceState::Disabled;
                }
            }
            self.release_rest();
            log::info!("disabled: every grab and held key released");
        }
    }

    /// Has the engine release every output key and forget what is held,
    /// and writes the releases, before any device is let go of.
    fn release_engine(&mut self) {
        self.engine.release_all(&mut self.out);
        self.flush();
    }

    /// Releases every key still down: the engine's view first, then
    /// whatever the sink itself pressed.
    pub(super) fn release_rest(&mut self) {
        for key in self.engine.output_down() {
            if let Err(e) = self.parts.sink.key(key.code(), 0) {
                log::warn!("releasing a held key: {e}");
                log::trace!("the key was {}", key.name());
            }
        }
        if let Err(e) = self.parts.sink.release_all() {
            log::warn!("releasing held keys: {e}");
        }
    }

    /// Releases everything and closes every device.
    pub fn shutdown(&mut self) {
        self.release_engine();
        for i in 0..self.records.len() {
            self.close(i);
            self.records[i].state = DeviceState::Left;
        }
        self.release_rest();
    }
}
