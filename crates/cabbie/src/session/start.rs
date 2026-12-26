//! Starting and stopping the session, in the order that keeps a second
//! cabbie or a broken config from ever grabbing a keyboard.

use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use cabbie_config::{Setting, SettingValue};
use cabbie_dbus::notifications::{BusClient, NOTIFY_TIMEOUT, Notifier};
use cabbie_dbus::reload::{ConfigWatcher, Reload, Reloader};
use cabbie_dbus::runtime::RuntimeStore;
use cabbie_dbus::{Log, ServiceHandle};
use cabbie_devices::Mode;
use cabbie_devices::serve::{Serve, ServeEvent};
use cabbie_kvm::ScreenFocus;

use super::effects::DesktopEffects;
use super::ibus::Ibus;
use super::kvm::{Bridge, Kvm};
use super::observer::{Announcements, StatusObserver, announcer};
use super::reload::Reloading;
use super::snapshot::Snapshot;
use super::{DaemonControl, Env, lock};

/// The running session. [`Session::stop`] it after the daemon returns.
pub struct Session {
    service: Arc<ServiceHandle<DaemonControl>>,
    #[cfg(test)]
    announcements: Arc<Announcements>,
    watcher: Option<ConfigWatcher>,
    kvm: Arc<Mutex<Kvm>>,
    bridge: Bridge,
    ibus: Option<Ibus>,
    threads: Vec<JoinHandle<()>>,
    notifier: Notifier,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

fn spawn_failed(what: &str) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("cannot start the {what} thread: {e}")
}

impl Session {
    /// Connects to the bus, loads the config and `runtime.toml`, takes the
    /// bus name, and starts reload and the KVM watcher. Returns the session
    /// and what the daemon should serve with, which sends on `tx`.
    ///
    /// Fails, with the message to print, when the bus cannot be reached,
    /// the config does not load (after one notification saying so), or
    /// another cabbie owns the name. Nothing has been grabbed by then.
    pub fn start(env: Env, tx: &Sender<ServeEvent>) -> Result<(Session, Serve), String> {
        let Env {
            roots,
            bus,
            runtime,
            kvm,
            debounce,
            log,
            environment,
        } = env;
        let bus_error = |e: zbus::Error| format!("cannot connect to the session bus: {e}");
        let notify_bus = bus
            .builder()
            .map_err(bus_error)?
            .method_timeout(NOTIFY_TIMEOUT);
        let client = BusClient::new(notify_bus.build().map_err(bus_error)?);
        let notifier = Notifier::spawn(client, log.clone());
        let mut reloader = Reloader::new(roots, Some(notifier.clone()));
        let config = match reloader.reload() {
            Reload::Loaded(config) => config,
            Reload::Failed { errors, .. } => {
                notifier.flush();
                return Err(errors.to_string());
            }
        };
        let (store, problem) = RuntimeStore::load(runtime);
        if let Some(problem) = problem {
            log(&problem);
        }
        let (features, settings) = store.state().apply(config.features(), config.settings());
        let runtime = Arc::new(Mutex::new(store));

        let (screen, changes) = ScreenFocus::new();
        let shared = Arc::new(Mutex::new(Snapshot::initial(
            &config,
            features,
            settings,
            &environment,
        )));
        let control = DaemonControl::new(tx.clone(), shared.clone(), screen.clone(), log.clone());
        let builder = bus.builder().map_err(bus_error)?;
        let service = cabbie_dbus::serve(builder, control, runtime.clone(), log.clone())
            .map_err(|e| e.to_string())?;
        let service = Arc::new(service);

        let (poke, pokes) = mpsc::channel();
        let announcements = Arc::new(Announcements::default());
        let (persist, persists) = mpsc::channel();
        let threads = vec![
            announcer(service.clone(), pokes, announcements.clone(), log.clone())
                .map_err(spawn_failed("status"))?,
            persister(runtime.clone(), persists, log.clone()).map_err(spawn_failed("runtime"))?,
        ];
        let bridge = Bridge::start(changes, tx.clone(), screen.clone())
            .map_err(spawn_failed("screen focus"))?;
        let kvm = Arc::new(Mutex::new(Kvm::new(kvm, screen.clone(), log.clone())));
        lock(&kvm).apply(config.screen_focus().watch);
        // Queued before the daemon reads a key. If IBus cannot be watched
        // it is assumed to run, as it does in a working session.
        let ibus = bus
            .builder()
            .and_then(|b| b.build())
            .map_err(|e| format!("cannot connect to the session bus: {e}"))
            .and_then(|conn| Ibus::start(conn, tx.clone()));
        let ibus = match ibus {
            Ok(watcher) => Some(watcher),
            Err(e) => {
                log(&format!("{e}; IBus is assumed to be running"));
                None
            }
        };

        let reloading = Reloading {
            tx: tx.clone(),
            service: service.clone(),
            runtime,
            kvm: kvm.clone(),
            shared: shared.clone(),
            log: log.clone(),
        };
        let on_reload = move |r| reloading.apply(r);
        let watcher = match ConfigWatcher::start(reloader, debounce, log.clone(), on_reload) {
            Ok(w) => Some(w),
            Err(e) => {
                log(&format!(
                    "cannot watch the config for changes; edits apply after a restart: {e}"
                ));
                None
            }
        };

        let mut opts = Serve::new(config, Mode::Normal);
        (opts.features, opts.settings) = (features, settings);
        opts.environment = environment;
        opts.effects = Box::new(DesktopEffects {
            shared: shared.clone(),
            notifier: notifier.clone(),
            tx: tx.clone(),
            persist,
            capslock: None,
            numlock: None,
            log: log.clone(),
        });
        opts.observer = Some(Box::new(StatusObserver {
            shared,
            screen,
            poke,
            announcements: announcements.clone(),
            notifier: notifier.clone(),
        }));
        let session = Session {
            service,
            #[cfg(test)]
            announcements,
            watcher,
            kvm,
            bridge,
            ibus,
            threads,
            notifier,
        };
        Ok((session, opts))
    }

    /// The service, for tests that look at it directly.
    #[cfg(test)]
    pub fn service(&self) -> &ServiceHandle<DaemonControl> {
        &self.service
    }

    /// Waits until the daemon has handled everything sent on `tx` so far,
    /// every change it observed has been announced, and every notification
    /// queued has been delivered.
    #[cfg(test)]
    pub fn settle(&self, tx: &Sender<ServeEvent>) {
        // Two rounds: a request an effect queued while the daemon handled
        // the earlier events (the forced-numpad flip) is in the channel
        // before the first round is answered, so the second covers it.
        let timeout = super::control::ANSWER_TIMEOUT;
        for _ in 0..2 {
            let noop = cabbie_devices::daemon::Control::Inspect(Box::new(|_, _| {}));
            assert_eq!(super::control::ask(tx, noop, timeout), Ok(()));
        }
        assert!(self.announcements.wait_idle(timeout), "announcer stuck");
        self.notifier.flush();
    }

    /// Stops reload and the watcher, waits for the session's threads, and
    /// releases the bus name. Call it once the daemon has returned (and
    /// dropped its observer and effects).
    pub fn stop(self) {
        let Session {
            service,
            watcher,
            kvm,
            bridge,
            ibus,
            threads,
            notifier,
            ..
        } = self;
        drop(watcher);
        lock(&kvm).stop();
        bridge.stop();
        if let Some(ibus) = ibus {
            ibus.stop();
        }
        for t in threads {
            let _ = t.join();
        }
        notifier.flush();
        // Last, once nothing can announce any more: released by a call the
        // bus answers, so a cabbie started right after finds the name free.
        if let Err(e) = service.connection().release_name(cabbie_dbus::BUS_NAME) {
            log::debug!("releasing {}: {e}", cabbie_dbus::BUS_NAME);
        }
        drop(service);
    }
}

/// Starts `cabbie-runtime`: saves the settings a builtin toggled, off the
/// daemon's main thread. Ends when every sender is gone.
fn persister(
    runtime: Arc<Mutex<RuntimeStore>>,
    toggles: Receiver<(Setting, SettingValue)>,
    log: Log,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("cabbie-runtime".into())
        .spawn(move || {
            for (setting, value) in toggles {
                let mut store = lock(&runtime);
                if let Err(e) = store.set_setting(setting, value) {
                    log(&format!("{}: {e}", store.path().display()));
                }
            }
        })
}
