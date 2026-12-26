//! Watching IBus (keys.md, Errors and edge cases: IBus is not running).
//!
//! `ibus-daemon` owns [`IBUS_NAME`] on the session bus while it runs. The
//! session asks whether the name has an owner when it starts, and
//! `cabbie-ibus` follows `NameOwnerChanged` for it from then on; each
//! answer goes to the engine, which skips `unicode` actions while IBus is
//! absent ([`cabbie_core::Engine::set_ibus_running`]). The log line and the
//! notification, once per session, come from the daemon's observer.

use std::io;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};

use cabbie_devices::daemon::{Control, EngineRemapper, Event};
use cabbie_devices::serve::ServeEvent;
use zbus::blocking::Connection;
use zbus::blocking::fdo::DBusProxy;
use zbus::names::BusName;

/// The name `ibus-daemon` owns on the session bus.
pub const IBUS_NAME: &str = "org.freedesktop.IBus";

/// The watcher: its own connection, closed to stop it.
pub struct Ibus {
    conn: Connection,
    thread: JoinHandle<()>,
}

impl std::fmt::Debug for Ibus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ibus").finish_non_exhaustive()
    }
}

/// A request that tells the engine whether IBus runs.
fn tell(running: bool) -> Control<EngineRemapper> {
    Control::Run(Box::new(move |e: &mut EngineRemapper, _| {
        e.engine_mut().set_ibus_running(running)
    }))
}

impl Ibus {
    /// Subscribes to owner changes of [`IBUS_NAME`] on `conn`, then asks
    /// whether it has an owner, so no change can fall between the two;
    /// queues the answer for the engine and starts `cabbie-ibus`. `conn`
    /// should be the watcher's own: [`Ibus::stop`] closes it.
    pub fn start(conn: Connection, tx: Sender<ServeEvent>) -> Result<Ibus, String> {
        let error = |e: zbus::Error| format!("cannot watch {IBUS_NAME}: {e}");
        let proxy = DBusProxy::new(&conn).map_err(error)?;
        let changes = proxy
            .receive_name_owner_changed_with_args(&[(0, IBUS_NAME)])
            .map_err(error)?;
        let name = BusName::try_from(IBUS_NAME).map_err(|e| error(e.into()))?;
        let running = proxy.name_has_owner(name).map_err(|e| error(e.into()))?;
        if running {
            log::info!("IBus is running");
        }
        // The daemon is gone only if the session is stopping.
        let _ = tx.send(Event::Control(tell(running)));
        let thread = thread::Builder::new()
            .name("cabbie-ibus".into())
            .spawn(move || {
                let mut was = running;
                for change in changes {
                    let Ok(args) = change.args() else { continue };
                    let now = args.new_owner().is_some();
                    if now == was {
                        continue;
                    }
                    was = now;
                    log::info!("IBus {}", if now { "started" } else { "stopped" });
                    if tx.send(Event::Control(tell(now))).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e: io::Error| format!("cannot start the IBus watcher thread: {e}"))?;
        Ok(Ibus { conn, thread })
    }

    /// Closes the connection, which ends `cabbie-ibus`, and waits for it.
    pub fn stop(self) {
        if let Err(e) = self.conn.close() {
            log::debug!("closing the IBus watcher's connection: {e}");
        }
        let _ = self.thread.join();
    }
}
