//! The engine side of the D-Bus service: each call is handed to the
//! daemon's main thread, which applies it, and the call waits for the
//! daemon to answer, so the status the service reads next includes it.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use cabbie_config::settings::SettingError;
use cabbie_config::{Feature, Focus, Setting, SettingValue};
use cabbie_core::reverse::display_chords;
use cabbie_dbus::{Control, EngineStatus, Log};
use cabbie_devices::daemon::{Control as Request, EngineRemapper, Event};
use cabbie_devices::serve::ServeEvent;
use cabbie_kvm::{FocusSource, ScreenFocus};

use super::kvm::follow;
use super::lock;
use super::snapshot::Shared;

/// How long a call waits for the daemon. It answers between key events,
/// so only a long `sleep_ms` sequence in progress delays it.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

/// Why [`ask`] did not hear back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unanswered {
    /// The daemon has stopped.
    Gone,
    /// It did not answer within the timeout.
    Slow,
}

/// Sends `request` to the daemon and waits until it has been handled and
/// observed: a marker queued behind it is answered.
pub fn ask(
    tx: &Sender<ServeEvent>,
    request: Request<EngineRemapper>,
    timeout: Duration,
) -> Result<(), Unanswered> {
    let (done, answer) = mpsc::channel();
    let marker = Request::Inspect(Box::new(move |_, _| {
        let _ = done.send(());
    }));
    for r in [request, marker] {
        tx.send(Event::Control(r)).map_err(|_| Unanswered::Gone)?;
    }
    answer.recv_timeout(timeout).map_err(|e| match e {
        RecvTimeoutError::Timeout => Unanswered::Slow,
        RecvTimeoutError::Disconnected => Unanswered::Gone,
    })
}

/// [`Control`] over the daemon's channel and the shared snapshot.
pub struct DaemonControl {
    tx: Sender<ServeEvent>,
    shared: Shared,
    screen: ScreenFocus,
    log: Log,
    timeout: Duration,
}

impl DaemonControl {
    pub fn new(tx: Sender<ServeEvent>, shared: Shared, screen: ScreenFocus, log: Log) -> Self {
        DaemonControl {
            tx,
            shared,
            screen,
            log,
            timeout: ANSWER_TIMEOUT,
        }
    }

    fn ask(&self, what: &str, request: Request<EngineRemapper>) {
        match ask(&self.tx, request, self.timeout) {
            Ok(()) => {}
            Err(Unanswered::Gone) => log::debug!("{what}: the daemon has stopped"),
            Err(Unanswered::Slow) => (self.log)(&format!(
                "{what}: the daemon did not answer within {} s; Status may lag behind",
                self.timeout.as_secs_f32()
            )),
        }
    }

    fn run(&self, what: &str, f: impl FnOnce(&mut EngineRemapper) + Send + 'static) {
        self.ask(what, Request::Run(Box::new(move |engine, _| f(engine))));
    }
}

impl std::fmt::Debug for DaemonControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DaemonControl").finish_non_exhaustive()
    }
}

impl Control for DaemonControl {
    fn set_focus(&mut self, focus: Focus) {
        let request = Request::Run(Box::new(move |engine: &mut EngineRemapper, out| {
            engine.apply(|e, o| e.set_focus(focus, o), out);
        }));
        self.ask("SetFocus", request);
    }

    /// The shared state takes it (latest write wins against the KVM
    /// watcher), and the engine follows before the call returns, releasing
    /// held keys at a transition.
    fn set_screen_focus(&mut self, has_focus: bool) {
        self.screen.set(has_focus, FocusSource::External);
        self.ask("SetScreenFocus", follow(self.screen.clone()));
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.ask("SetEnabled", Request::SetEnabled(enabled));
    }

    fn set_feature(&mut self, feature: Feature, on: bool) {
        self.run("SetFeature", move |e| {
            e.engine_mut().set_feature(feature, on)
        });
    }

    fn set_setting(&mut self, setting: Setting, value: SettingValue) -> Result<(), SettingError> {
        let mut check = lock(&self.shared).engine.settings;
        check.set(setting, value)?;
        self.ask("SetSetting", Request::Setting(setting, value));
        Ok(())
    }

    fn status(&self) -> EngineStatus {
        lock(&self.shared).read(self.screen.has_focus())
    }

    /// The daemon copies what the lookup needs ([`Engine::reverse_live`])
    /// between key events, for the keyboard `Status()` reports and with
    /// the enable switch as the snapshot has it; the search itself runs
    /// here, on a scratch engine, so typing is never held up by it. If
    /// the daemon does not answer, every answer is `""`.
    ///
    /// [`Engine::reverse_live`]: cabbie_core::Engine::reverse_live
    fn display_chords(&self, app_id: &str, wm_class: &str, accels: &[String]) -> Vec<String> {
        let (send, live) = mpsc::channel();
        let shared = self.shared.clone();
        let copy = Request::Run(Box::new(move |engine: &mut EngineRemapper, _| {
            let (device, enabled) = {
                let snap = lock(&shared);
                (snap.current, snap.engine.enabled)
            };
            let mut live = engine.engine().reverse_live(device);
            live.enabled = enabled;
            let _ = send.send(live);
        }));
        if self.tx.send(Event::Control(copy)).is_err() {
            log::debug!("DisplayChords: the daemon has stopped");
            return vec![String::new(); accels.len()];
        }
        match live.recv_timeout(self.timeout) {
            Ok(live) => return display_chords(&live, app_id, wm_class, accels),
            Err(RecvTimeoutError::Disconnected) => {
                log::debug!("DisplayChords: the daemon has stopped")
            }
            Err(RecvTimeoutError::Timeout) => (self.log)(&format!(
                "DisplayChords: the daemon did not answer within {} s",
                self.timeout.as_secs_f32()
            )),
        }
        vec![String::new(); accels.len()]
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    fn noop() -> Request<EngineRemapper> {
        Request::Inspect(Box::new(|_, _| {}))
    }

    #[test]
    fn a_stopped_daemon_is_gone() {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        assert_eq!(ask(&tx, noop(), ANSWER_TIMEOUT), Err(Unanswered::Gone));
    }

    #[test]
    fn a_daemon_that_never_answers_is_slow() {
        // The daemon's end stays open and nothing is handled.
        let (tx, _rx) = mpsc::channel();
        let timeout = Duration::from_millis(10);
        assert_eq!(ask(&tx, noop(), timeout), Err(Unanswered::Slow));
    }

    #[test]
    fn a_daemon_that_drops_the_marker_unhandled_is_gone() {
        let (tx, rx) = mpsc::channel::<ServeEvent>();
        let daemon = thread::spawn(move || {
            // Takes both and stops without handling them.
            let _ = (rx.recv(), rx.recv());
        });
        assert_eq!(ask(&tx, noop(), ANSWER_TIMEOUT), Err(Unanswered::Gone));
        daemon.join().unwrap();
    }
}
