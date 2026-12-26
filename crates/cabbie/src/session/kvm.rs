//! The KVM watcher (keys.md, Screen focus), started and stopped as
//! `screen_focus.watch` says, and the thread that carries screen-focus
//! changes to the engine.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use cabbie_dbus::Log;
use cabbie_devices::daemon::{Control, EngineRemapper, Event};
use cabbie_devices::serve::ServeEvent;
use cabbie_kvm::{FocusChange, KvmWatcher, ScreenFocus, WatchEvent, WatcherConfig};

use super::lock;

/// The watcher, when it runs.
pub struct Kvm {
    config: WatcherConfig,
    focus: ScreenFocus,
    watcher: Option<KvmWatcher>,
    log: Log,
}

impl Kvm {
    pub fn new(config: WatcherConfig, focus: ScreenFocus, log: Log) -> Kvm {
        Kvm {
            config,
            focus,
            watcher: None,
            log,
        }
    }

    pub fn running(&self) -> bool {
        self.watcher.is_some()
    }

    /// Starts or stops the watcher to match `watch`. Stopping it puts
    /// screen focus back on if the watcher had turned it off; a failure to
    /// start leaves screen focus on, with one warning.
    pub fn apply(&mut self, watch: bool) {
        match (watch, self.watcher.take()) {
            (true, Some(w)) => self.watcher = Some(w),
            (true, None) => match KvmWatcher::spawn(self.config.clone(), self.focus.clone()) {
                Ok((w, events)) => {
                    log_events(events, self.log.clone());
                    self.watcher = Some(w);
                    log::info!("KVM watcher started");
                }
                Err(e) => (self.log)(&format!(
                    "cannot start the KVM watcher, screen focus assumed on: {e}"
                )),
            },
            (false, Some(w)) => {
                w.stop();
                log::info!("KVM watcher stopped (screen_focus.watch is off)");
            }
            (false, None) => {}
        }
    }

    pub fn stop(&mut self) {
        self.apply(false);
    }
}

impl std::fmt::Debug for Kvm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Kvm")
            .field("running", &self.running())
            .finish_non_exhaustive()
    }
}

/// Logs what the watcher reports; a failure is a warning, once each time
/// it fails. Ends when the watcher stops.
fn log_events(events: Receiver<WatchEvent>, log: Log) {
    let spawned = thread::Builder::new()
        .name("cabbie-kvm-log".into())
        .spawn(move || {
            for event in events {
                match event {
                    WatchEvent::Failed(e) => log(&e.to_string()),
                    WatchEvent::Following { product, pid, log } => {
                        log::info!("KVM: following {product} (pid {pid}) in {}", log.display())
                    }
                    WatchEvent::Client { product } => {
                        log::info!("KVM: {product} runs as a client; screen focus stays on")
                    }
                    WatchEvent::Idle => log::debug!("KVM: no keyboard-sharing server runs"),
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("cannot log the KVM watcher's events: {e}");
    }
}

/// A request that sets the engine's screen focus to the shared state's
/// value when it runs, not when it was sent: requests from D-Bus and the
/// watcher applied in any order end at the latest write.
pub fn follow(screen: ScreenFocus) -> Control<EngineRemapper> {
    Control::Run(Box::new(move |e: &mut EngineRemapper, out| {
        let on = screen.has_focus();
        e.apply(|engine, o| engine.set_screen_focus(on, o), out);
    }))
}

/// `cabbie-screen`, which hands each screen-focus change to the engine.
#[derive(Debug)]
pub struct Bridge {
    screen: Arc<Mutex<Option<ScreenFocus>>>,
}

impl Bridge {
    /// Starts the thread. Each change, in write order, becomes a
    /// [`follow`] request; the engine releases held keys at a transition.
    pub fn start(
        changes: Receiver<FocusChange>,
        tx: Sender<ServeEvent>,
        screen: ScreenFocus,
    ) -> std::io::Result<Bridge> {
        let slot = Arc::new(Mutex::new(Some(screen)));
        let held = slot.clone();
        thread::Builder::new()
            .name("cabbie-screen".into())
            .spawn(move || {
                for change in changes {
                    log::info!(
                        "screen focus {}",
                        if change.has_focus { "on" } else { "off" }
                    );
                    let Some(screen) = lock(&held).clone() else {
                        break;
                    };
                    if tx.send(Event::Control(follow(screen))).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Bridge { screen: slot })
    }

    /// Lets go of the bridge's own [`ScreenFocus`], so the thread ends once
    /// the session's others are gone.
    pub fn stop(&self) {
        lock(&self.screen).take();
    }
}
