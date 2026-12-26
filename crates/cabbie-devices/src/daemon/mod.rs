//! The daemon core behind `cabbie serve`: device events in, engine,
//! pacing, uinput out.
//!
//! Threads and channels (no async runtime):
//!
//! - one reader thread per open device ([`crate::linux::reader`]) and the
//!   hotplug watcher ([`crate::linux::hotplug`]) send [`DeviceMsg`]s;
//! - anything else (signals, D-Bus, the KVM watcher, config reload)
//!   sends [`Control`]s;
//! - both arrive as [`Event`]s on one channel, which the main thread
//!   drains in [`Daemon::run`]. The main thread owns the engine, the
//!   outputs and every device record, sleeps until the next event or the
//!   engine's next deadline, and is the only writer to uinput. An
//!   [`Observer`] hears about every change worth reporting.
//!
//! Everything the daemon touches is behind a trait: [`Remapper`] (the
//! engine, which also paces its output), [`Sink`] (uinput), [`Sleeper`],
//! [`Backend`] (opening and closing devices) and [`Effects`] (exec and
//! notifications), so the whole loop runs in unit tests against fakes.

mod buttons;
mod core;
mod devices;
mod dump;
mod effects;
mod frame;
mod held;
mod lifecycle;
mod observe;
mod pacing;
mod remapper;
mod run;
#[cfg(test)]
mod tests;

use std::io;
use std::sync::Arc;
use std::time::Duration;

use cabbie_core::{DeviceId, OutEvent, PointerActivity};

use crate::facts::DeviceFacts;
use crate::kbtype;
use crate::linux::open::OpenError;
use crate::linux::translate::Kind;

pub use self::core::{Daemon, MAX_ATTEMPTS, Parts, RETRY_INTERVAL, StartError};
pub use devices::{DeviceState, Record};
pub use effects::{DaemonEffect, Effects, LogEffects, spawn};
pub use frame::{FRAME_CAPACITY, Frame, FrameFull};
pub use observe::{Observer, Reload};
pub use pacing::Step;
pub use remapper::{EngineRemapper, Remapper};

/// One raw input event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RawEvent {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

/// What device threads and the hotplug watcher report.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DeviceMsg {
    /// A key event from a grabbed keyboard.
    Key {
        dev: DeviceId,
        code: u16,
        value: i32,
    },
    /// One frame of a combo receiver's pointer events, to forward.
    Pointer { dev: DeviceId, frame: Frame },
    /// A watched pointer moved, scrolled, was touched or clicked; `kind`
    /// says whether it was a button press or the wheel.
    Activity {
        dev: DeviceId,
        kind: PointerActivity,
    },
    /// A keyboard opened with a key or button down (`Opened::Held`) was
    /// grabbed once everything on it was released. `serial` is the one
    /// `open` returned; `leds` its LED state then.
    Grabbed {
        dev: DeviceId,
        serial: u64,
        leds: Option<Leds>,
    },
    /// That grab failed; the reader has stopped. `busy`: another program
    /// holds a grab (`EBUSY`).
    GrabFailed {
        dev: DeviceId,
        serial: u64,
        busy: bool,
        error: String,
    },
    /// The device went away (`POLLERR`/`POLLHUP`, `ENODEV`), and its
    /// thread has stopped: it is removed, as if the hotplug watcher had
    /// reported its node's removal, which may follow.
    Unplugged { dev: DeviceId },
    /// The device's thread stopped because a read failed otherwise.
    Gone { dev: DeviceId, error: String },
    /// `/dev/input/<event>` appeared or changed (permissions, ownership).
    Appeared { event: String },
    /// `/dev/input/<event>` was removed.
    Removed { event: String },
}

/// What the rest of the daemon asks the main thread to do.
pub enum Control<R> {
    /// `SetEnabled`: false releases every grab and held key; true grabs
    /// again (except devices busy elsewhere until they are replugged).
    SetEnabled(bool),
    /// Write the diagnostics dump to the log (F15).
    DumpDiagnostics,
    /// Release everything and leave [`Daemon::run`].
    Shutdown(String),
    /// Look at every device record and whether cabbie is enabled (for
    /// `Status`, diagnostics and tests).
    Inspect(InspectFn),
    /// Run a closure on the engine on the main thread; whatever it writes
    /// to the output goes out like any engine output.
    Run(RunFn<R>),
    /// A config reload: swap the config and apply the device rules again.
    Reload(Box<Reload>),
    /// A runtime setting, which can retype keyboards.
    Setting(cabbie_config::Setting, cabbie_config::SettingValue),
}

impl<R> std::fmt::Debug for Control<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Control::SetEnabled(on) => write!(f, "SetEnabled({on})"),
            Control::DumpDiagnostics => write!(f, "DumpDiagnostics"),
            Control::Shutdown(why) => write!(f, "Shutdown({why:?})"),
            Control::Inspect(_) => write!(f, "Inspect(..)"),
            Control::Run(_) => write!(f, "Run(..)"),
            Control::Reload(r) => write!(f, "{r:?}"),
            Control::Setting(s, v) => write!(f, "Setting({s}, {v})"),
        }
    }
}

/// A closure for [`Control::Run`].
pub type RunFn<R> = Box<dyn FnOnce(&mut R, &mut Vec<OutEvent>) + Send>;

/// A closure for [`Control::Inspect`].
pub type InspectFn = Box<dyn FnOnce(&[Record], bool) + Send>;

/// One message to the main thread.
#[derive(Debug)]
pub enum Event<R> {
    Device(DeviceMsg),
    Control(Control<R>),
}

/// How device threads deliver [`DeviceMsg`]s; returns false once the
/// daemon is gone.
pub type Notify = Arc<dyn Fn(DeviceMsg) -> bool + Send + Sync>;

/// A [`Notify`] that sends to the daemon's channel.
pub fn notifier<R: 'static>(tx: std::sync::mpsc::Sender<Event<R>>) -> Notify {
    Arc::new(move |msg| tx.send(Event::Device(msg)).is_ok())
}

/// cabbie's outputs: the uinput keyboard and pointer.
pub trait Sink {
    /// Writes one key event and a `SYN_REPORT` on the keyboard.
    fn key(&mut self, code: u16, value: i32) -> io::Result<()>;
    /// Writes one frame on the pointer, then a `SYN_REPORT`.
    fn pointer(&mut self, events: &[RawEvent]) -> io::Result<()>;
    /// Releases every key and pointer button this sink has pressed and
    /// not released.
    fn release_all(&mut self) -> io::Result<()>;
}

/// Waits between paced output steps.
pub trait Sleeper {
    fn sleep(&mut self, d: Duration);
}

/// [`std::thread::sleep`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ThreadSleeper;

impl Sleeper for ThreadSleeper {
    fn sleep(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// The LED state of a keyboard when it was opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Leds {
    pub numlock: bool,
    pub capslock: bool,
}

/// What [`Backend::open`] did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opened {
    /// Watched, or grabbed; for a keyboard, its LED state.
    Ready(Option<Leds>),
    /// A keyboard with a key or button down, opened without a grab (a
    /// grab now would leave that key down on the desktop). Its reader
    /// passes nothing on, and grabs it once everything on it is released;
    /// it then sends [`DeviceMsg::Grabbed`], or [`DeviceMsg::GrabFailed`],
    /// with this `serial`, which no other open of any device shares.
    Held { serial: u64 },
}

/// Finding, opening and closing devices.
pub trait Backend {
    /// The event nodes there are now (`event3`, …), in numeric order.
    fn list(&mut self) -> io::Result<Vec<String>>;
    /// What `event` reports, without opening it.
    fn facts(&mut self, event: &str) -> io::Result<DeviceFacts>;
    /// Opens `event` for `kind` and starts its reader as `dev`. A keyboard
    /// is grabbed at once if nothing on it is down, and held otherwise
    /// ([`Opened`]).
    fn open(&mut self, event: &str, dev: DeviceId, kind: Kind) -> Result<Opened, OpenError>;
    /// Stops `dev`'s reader and closes it, releasing a grab.
    fn close(&mut self, dev: DeviceId);
    /// Sets a grabbed keyboard's LEDs.
    fn set_leds(&mut self, dev: DeviceId, leds: Leds);
    /// Whether udev has finished with `event`: it applies a new node's
    /// permissions first and adds its `/dev/input/by-id` links after, so
    /// until it is done the facts can lack the links rules match on. True
    /// where nothing says otherwise.
    fn ready(&mut self, _event: &str) -> bool {
        true
    }
}

/// The type resolution of a keyboard, kept for `devices` and diagnostics.
pub type TypeInfo = (cabbie_config::KbType, kbtype::Step);
