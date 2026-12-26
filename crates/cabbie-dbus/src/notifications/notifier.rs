//! The notification thread: callers queue, the thread talks to the bus.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use super::{Kind, Notification, NotificationClient};
use crate::service::Log;

enum Command {
    Show(Notification),
    Flush(Sender<()>),
}

/// A handle to the notification thread. Cloning it is cheap and every
/// clone feeds the same thread; the thread ends when the last clone is
/// dropped, after showing what was already queued.
#[derive(Clone)]
pub struct Notifier {
    tx: Sender<Command>,
    ibus_warned: Arc<AtomicBool>,
}

impl Notifier {
    /// Starts the thread. Failures to show a notification (no notification
    /// daemon, a timeout) are reported to `log` once, then not again until
    /// a notification has been shown in between.
    pub fn spawn(client: impl NotificationClient, log: Log) -> Notifier {
        let (tx, rx) = channel();
        thread::Builder::new()
            .name("cabbie-notify".into())
            .spawn(move || run(client, &rx, &log))
            .expect("spawn the notification thread");
        Notifier {
            tx,
            ibus_warned: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Queues `n`. Never blocks and never fails: notifications are best
    /// effort.
    pub fn send(&self, n: Notification) {
        let _ = self.tx.send(Command::Show(n));
    }

    /// Queues the IBus warning if this is the first call for this notifier
    /// and its clones, which share one session. Returns whether it was
    /// queued.
    pub fn ibus_missing(&self) -> bool {
        let first = !self.ibus_warned.swap(true, Ordering::SeqCst);
        if first {
            self.send(Notification::ibus_missing());
        }
        first
    }

    /// Waits until everything queued before this call has been handed to
    /// the notification daemon or has failed.
    pub fn flush(&self) {
        let (done, wait) = channel();
        if self.tx.send(Command::Flush(done)).is_ok() {
            let _ = wait.recv();
        }
    }
}

impl fmt::Debug for Notifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Notifier")
            .field("ibus_warned", &self.ibus_warned.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

fn run(mut client: impl NotificationClient, rx: &Receiver<Command>, log: &Log) {
    let mut shown: HashMap<Kind, u32> = HashMap::new();
    let mut failing = false;
    for command in rx {
        let n = match command {
            Command::Show(n) => n,
            Command::Flush(done) => {
                let _ = done.send(());
                continue;
            }
        };
        let replaces = if n.kind.replaces_previous() {
            shown.get(&n.kind).copied().unwrap_or(0)
        } else {
            0
        };
        match client.notify(&n, replaces) {
            Ok(id) => {
                failing = false;
                if n.kind.replaces_previous() {
                    shown.insert(n.kind, id);
                }
            }
            Err(e) => {
                if !failing {
                    log(&format!("cannot show notifications: {e}"));
                }
                failing = true;
            }
        }
    }
}
