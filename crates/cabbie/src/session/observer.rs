//! Keeping the snapshot current from the daemon's main thread, and
//! announcing the changes that started there.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use cabbie_dbus::notifications::{Kind, Notification, Notifier};
use cabbie_dbus::{Log, ServiceHandle};
use cabbie_devices::daemon::{EngineRemapper, Observer, Record};
use cabbie_kvm::ScreenFocus;

use super::DaemonControl;
use super::lock;
use super::snapshot::{Shared, Snapshot};

/// The daemon's [`Observer`]: takes a fresh [`Snapshot`], carries
/// `keymap_generation` over to it ([`Snapshot::carry`]), and when it
/// differs from the last one stores it and pokes the announcer. A change
/// of `forced_numpad`, from whichever source, is notified here.
pub struct StatusObserver {
    pub shared: Shared,
    pub screen: ScreenFocus,
    pub poke: Sender<()>,
    pub announcements: Arc<Announcements>,
    pub notifier: Notifier,
}

/// How many changes the observer has asked to announce, and how many the
/// announcer has handled, so a test can wait until it is idle.
#[derive(Debug, Default)]
pub struct Announcements {
    poked: AtomicU64,
    done: Mutex<u64>,
    handled: Condvar,
}

impl Announcements {
    fn poke(&self, poke: &Sender<()>) {
        self.poked.fetch_add(1, Ordering::SeqCst);
        // The announcer is gone only once the session stops.
        let _ = poke.send(());
    }

    /// Waits until every change poked so far has been announced.
    #[cfg(test)]
    pub fn wait_idle(&self, timeout: std::time::Duration) -> bool {
        let target = self.poked.load(Ordering::SeqCst);
        let done = lock(&self.done);
        let (done, _) = self
            .handled
            .wait_timeout_while(done, timeout, |d| *d < target)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *done >= target
    }
}

impl Observer<EngineRemapper> for StatusObserver {
    fn observe(&mut self, engine: &mut EngineRemapper, records: &[Record], enabled: bool) {
        let mut next = Snapshot::take(engine, records, enabled, self.screen.has_focus());
        let mut snap = lock(&self.shared);
        next.carry(&snap);
        if *snap == next {
            return;
        }
        let numpad = next.engine.settings.forced_numpad;
        let toggled = snap.engine.settings.forced_numpad != numpad;
        let gate = next.notifications;
        *snap = next;
        drop(snap);
        if toggled && Kind::ForcedNumpad.enabled_in(&gate) {
            self.notifier.send(Notification::forced_numpad(numpad));
        }
        self.announcements.poke(&self.poke);
    }
}

/// Starts `cabbie-status`: for each burst of pokes, one
/// [`ServiceHandle::refresh`], which sends `StatusChanged` if `Status()`
/// changed in more than the focus title. A change that came from a D-Bus
/// call was already announced by that call, so it sends nothing twice.
/// The thread ends when every poke sender is gone.
pub fn announcer(
    service: Arc<ServiceHandle<DaemonControl>>,
    pokes: Receiver<()>,
    announcements: Arc<Announcements>,
    log: Log,
) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("cabbie-status".into())
        .spawn(move || {
            while pokes.recv().is_ok() {
                while pokes.try_recv().is_ok() {}
                let target = announcements.poked.load(Ordering::SeqCst);
                if let Err(e) = service.refresh() {
                    log(&format!("cannot send StatusChanged: {e}"));
                }
                *lock(&announcements.done) = target;
                announcements.handled.notify_all();
            }
        })
}
