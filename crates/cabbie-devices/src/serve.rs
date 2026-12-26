//! `cabbie serve`, wired end to end: the real engine, pacing, uinput
//! outputs, device threads and the hotplug watcher, on the daemon loop.
//!
//! The binary calls [`serve`] with a channel whose sender it also hands to
//! its signal, D-Bus, KVM and config-reload threads; device integration
//! tests call it the same way in test mode. [`serve_with`] runs the same
//! daemon over other [`Io`], for tests of the layers above it.

use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use cabbie_config::{Config, Features, Settings};
use cabbie_core::env::Environment;
use cabbie_core::{Engine, SystemClock};

use crate::daemon::{
    Backend, Daemon, Effects, EngineRemapper, Event, LogEffects, Observer, Parts, Sink, Sleeper,
    StartError, ThreadSleeper, notifier,
};
use crate::linux::backend::LinuxBackend;
use crate::linux::hotplug;
use crate::linux::sysfs::Roots;
use crate::linux::uinput::Outputs;
use crate::mode::Mode;

/// The daemon's event channel, as [`serve`] runs it.
pub type ServeEvent = Event<EngineRemapper>;

/// A one-shot hook.
pub type Hook = Box<dyn FnOnce() + Send>;

/// What to serve.
pub struct Serve {
    pub config: Arc<Config>,
    /// The features and settings to start with: the config's, with the
    /// runtime toggles layered over them.
    pub features: Features,
    pub settings: Settings,
    /// The desktop, distro and desktop version `when` tests, given to the
    /// engine before the first key.
    pub environment: Environment,
    pub mode: Mode,
    pub roots: Roots,
    /// Carries out the engine's effects (exec, notifications, builtins).
    pub effects: Box<dyn Effects + Send>,
    /// Hears about every change `Status()` reports.
    pub observer: Option<Box<dyn Observer<EngineRemapper> + Send>>,
    /// Called once every device present at start has been opened.
    pub on_started: Option<Hook>,
    /// Called after everything was released on shutdown, while the output
    /// devices still exist.
    pub on_stopped: Option<Hook>,
}

impl Serve {
    /// Serving `config` in `mode` with its own features and settings, an
    /// unknown environment, the real `/dev` and `/sys`, effects that only
    /// log, and no hooks.
    pub fn new(config: Arc<Config>, mode: Mode) -> Serve {
        Serve {
            features: config.features(),
            settings: *config.settings(),
            environment: Environment::default(),
            config,
            mode,
            roots: Roots::default(),
            effects: Box::new(LogEffects),
            observer: None,
            on_started: None,
            on_stopped: None,
        }
    }
}

impl fmt::Debug for Serve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Serve")
            .field("environment", &self.environment)
            .field("mode", &self.mode)
            .field("roots", &self.roots)
            .finish_non_exhaustive()
    }
}

/// Why `serve` stopped before it got going.
#[derive(Debug)]
pub enum ServeError {
    /// cabbie's output devices could not be created.
    Uinput(io::Error),
    /// `/dev/input` could not be watched for hotplug.
    Watch(notify::Error),
    Start(StartError),
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::Uinput(e) if e.kind() == io::ErrorKind::PermissionDenied => write!(
                f,
                "no permission to write /dev/uinput. Add your user to the `input` group \
                 (then log in again), and install cabbie's udev rule for uinput \
                 (KERNEL==\"uinput\" in /etc/udev/rules.d/70-cabbie-input.rules, `sh install/install.sh install --with-keys`); \
                 `cabbie doctor` checks both"
            ),
            ServeError::Uinput(e) if e.kind() == io::ErrorKind::NotFound => write!(
                f,
                "/dev/uinput does not exist: the uinput module is not loaded. Load it \
                 (`sudo modprobe uinput`) and install /etc/modules-load.d/uinput.conf \
                 (`sh install/install.sh install --with-keys`) so it loads at boot"
            ),
            ServeError::Uinput(e) => write!(f, "cannot create cabbie's output devices: {e}"),
            ServeError::Watch(e) => write!(f, "cannot watch /dev/input for new devices: {e}"),
            ServeError::Start(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ServeError {}

/// Runs the daemon until a shutdown, returning why it stopped. `tx` is the
/// sender of `rx`; device threads and the hotplug watcher send on clones of
/// it.
pub fn serve(
    opts: Serve,
    tx: Sender<ServeEvent>,
    rx: Receiver<ServeEvent>,
) -> Result<String, ServeError> {
    let outputs = Outputs::create(&opts.mode).map_err(ServeError::Uinput)?;
    let notify = notifier(tx);
    // Watch before listing, so a device plugged in meanwhile is not missed.
    let _watcher = hotplug::watch(&opts.roots, notify.clone()).map_err(ServeError::Watch)?;
    let io = Io {
        sink: Box::new(outputs),
        sleeper: Box::new(ThreadSleeper),
        backend: Box::new(LinuxBackend::new(
            opts.roots.clone(),
            opts.mode.clone(),
            notify,
        )),
    };
    serve_with(opts, io, &rx).map_err(ServeError::Start)
}

/// Where the daemon's input and output go: uinput and evdev for
/// [`serve`], fakes in tests of the layers above.
#[allow(missing_debug_implementations)]
pub struct Io {
    pub sink: Box<dyn Sink>,
    pub sleeper: Box<dyn Sleeper>,
    pub backend: Box<dyn Backend>,
}

/// Runs the daemon over `io` with the real engine, given `opts`'s
/// environment before it reads a key, until a shutdown, returning why it
/// stopped.
pub fn serve_with(opts: Serve, io: Io, rx: &Receiver<ServeEvent>) -> Result<String, StartError> {
    let Serve {
        config,
        features,
        settings,
        environment,
        mode,
        roots: _,
        effects,
        observer,
        on_started,
        on_stopped,
    } = opts;
    let parts = Parts {
        sink: io.sink,
        sleeper: io.sleeper,
        backend: io.backend,
        effects,
    };
    let rules = config.devices().clone();
    let mut engine = Engine::new(config, Arc::new(SystemClock));
    engine.set_toggles(features, settings);
    engine.set_environment(environment);
    let mut daemon = Daemon::new(EngineRemapper::new(engine), parts, rules, settings, mode);
    if let Some(observer) = observer {
        daemon.set_observer(observer);
    }
    daemon.start()?;
    if let Some(hook) = on_started {
        hook();
    }
    let reason = daemon.run(rx);
    if let Some(hook) = on_stopped {
        hook();
    }
    Ok(reason)
}

#[cfg(test)]
mod environment_tests;
#[cfg(test)]
mod panic_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uinput_errors_name_the_fix() {
        let perm = ServeError::Uinput(io::ErrorKind::PermissionDenied.into()).to_string();
        assert!(perm.contains("`input` group"), "{perm}");
        assert!(perm.contains("70-cabbie-input.rules"), "{perm}");
        assert!(perm.contains("cabbie doctor"), "{perm}");
        let missing = ServeError::Uinput(io::ErrorKind::NotFound.into()).to_string();
        assert!(missing.contains("uinput module"), "{missing}");
        assert!(
            missing.contains("/etc/modules-load.d/uinput.conf"),
            "{missing}"
        );
        let other = ServeError::Uinput(io::Error::other("boom")).to_string();
        assert_eq!(other, "cannot create cabbie's output devices: boom");
    }

    #[test]
    fn start_errors_pass_through() {
        let e = ServeError::Start(StartError::List(io::ErrorKind::NotFound.into()));
        assert!(e.to_string().starts_with("cannot list /dev/input: "));
    }
}
