//! C1: the menu shows the chord the user presses, as cabbie maps it for
//! the focused app ("⇧⌘Z"), next to the accelerator the app listens for
//! (`accel`, unchanged). cabbie owns its mapping; snake only asks
//! (`DisplayChords`), caches the answers per app for cabbie's current
//! owner and keymap generation, and formats them (`glyphs`).
//!
//! - FocusChanged never waits: it starts a lookup of the frame's
//!   accelerators in the background (`prefetch`).
//! - OpenSubmenu decorates its items from the cache, waiting at most
//!   `OPEN_WAIT` for what is missing. Past it the items go out raw, and
//!   when the lookup lands with a chord to show while the same focus is
//!   current, MenusChanged has the extension read the bar again, once.
//! - No cabbie, an error, an older cabbie, a wrong reply or "" for an
//!   entry: the raw accelerator is shown (no `accel_display`).
//! - A new keymap generation or a new owner clears the cache and raises
//!   MenusChanged (`watch`). No lock is held across a call to cabbie.

pub(crate) mod accel;
pub(crate) mod cache;
pub(crate) mod client;
pub(crate) mod glyphs;
mod watch;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::object_server::SignalEmitter;
use zbus::Connection;

use crate::app_call::within;
use crate::daemon::Daemon;
use crate::model::MenuItem;

use cache::{App, Cache, Start};

/// How long a menu open waits for a lookup it needs.
pub(crate) const OPEN_WAIT: Duration = Duration::from_millis(100);

/// The connection snake emits MenusChanged on, once it has one.
type DaemonConn = Arc<tokio::sync::Mutex<Option<Connection>>>;

pub(crate) struct Chords {
    conn: Connection,
    daemon_conn: DaemonConn,
    /// The latest focus generation started (`State::focus_seq`).
    focus_seq: Arc<AtomicU64>,
    rt: tokio::runtime::Handle,
    cache: Mutex<Cache>,
}

impl std::fmt::Debug for Chords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Chords")
    }
}

impl Chords {
    pub(crate) fn new(
        conn: Connection,
        daemon_conn: DaemonConn,
        focus_seq: Arc<AtomicU64>,
        rt: tokio::runtime::Handle,
    ) -> Arc<Self> {
        Arc::new(Chords {
            conn,
            daemon_conn,
            focus_seq,
            rt,
            cache: Mutex::default(),
        })
    }

    /// Starts following cabbie's owner and keymap generation.
    pub(crate) fn watch(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move { watch::run(this).await });
    }

    /// Starts looking up `accels` (as items carry them) for `app`, without
    /// waiting for the answer.
    pub(crate) fn prefetch(self: &Arc<Self>, app: &App, accels: &[String]) {
        let wanted = gtk_accels(accels);
        let plan = self.cache.lock().unwrap().plan(app, &wanted);
        if let Some(start) = plan.start {
            self.start(start);
        }
    }

    /// Sets `accel_display` on `items` (for focus `focus` of `app`) from
    /// the cache, waiting at most `OPEN_WAIT` for lookups still missing.
    pub(crate) async fn decorate(self: &Arc<Self>, app: &App, focus: u64, items: &mut [MenuItem]) {
        let raw = accel::accels(items);
        if raw.is_empty() {
            return;
        }
        let plan = self.cache.lock().unwrap().plan(app, &gtk_accels(&raw));
        if let Some(start) = plan.start {
            self.start(start);
        }
        if !plan.wait.is_empty() {
            let waits = plan
                .wait
                .iter()
                .map(|(_, rx)| rx.clone())
                .collect::<Vec<_>>();
            let all = async {
                for rx in waits {
                    // Closed when the lookup has landed.
                    let _ = rx.recv().await;
                }
            };
            if within(OPEN_WAIT, all).await.is_none() {
                let ids: Vec<u64> = plan.wait.iter().map(|(id, _)| *id).collect();
                println!("  [chords] cabbie did not answer within {OPEN_WAIT:?}: raw accelerators for now");
                self.cache.lock().unwrap().stopped_waiting(&ids, focus);
            }
        }
        let cache = self.cache.lock().unwrap();
        accel::decorate(items, &|a: &str| {
            accel::to_gtk(a).and_then(|g| cache.chord(app, &g).map(str::to_string))
        });
    }

    /// Calls cabbie for `start`, off the caller, and lands the outcome.
    fn start(self: &Arc<Self>, start: Start) {
        let this = self.clone();
        self.rt.spawn(async move {
            let outcome = client::display_chords(&this.conn, &start.app, &start.accels).await;
            let landed = this.cache.lock().unwrap().land(start.id, start.epoch, &start.app, &start.accels, outcome);
            // Wakes the menu opens waiting for this lookup.
            drop(start.done);
            if !landed.kept {
                println!("  [chords] a lookup from before cabbie changed was dropped");
            }
            if let Some(focus) = landed.notify {
                if this.focus_seq.load(Ordering::SeqCst) == focus {
                    println!("  [chords] cabbie answered late for the current focus: emitting MenusChanged");
                    this.menus_changed().await;
                }
            }
        });
    }

    /// Asks the extension to read the bar again.
    async fn menus_changed(&self) {
        let conn = self
            .daemon_conn
            .lock()
            .await
            .clone()
            .unwrap_or(self.conn.clone());
        match SignalEmitter::new(&conn, "/com/escapefromny/snake") {
            Ok(ctxt) => {
                let _ = Daemon::menus_changed(&ctxt).await;
            }
            Err(e) => eprintln!("  [chords] SignalEmitter failed: {e}"),
        }
    }
}

/// `accels` in GTK syntax, those that parse, once each.
fn gtk_accels(accels: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in accels.iter().filter_map(|a| accel::to_gtk(a)) {
        if !out.contains(&g) {
            out.push(g);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_parseable_accelerators_are_asked_for_once_each() {
        let raw: Vec<String> = [
            "<Primary>w",
            "Ctrl+W",
            "",
            "<Hyper>x",
            "Ctrl+Shift+Z",
            "<Primary>w",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            gtk_accels(&raw),
            ["<Primary>w", "<Control>w", "<Control><Shift>z"]
        );
    }
}
