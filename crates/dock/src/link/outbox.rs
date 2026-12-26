//! The outbox: messages for the host go through a bounded channel to a
//! writer thread. When it is full the message is dropped and counted (a
//! host that does not read is a shell that is stuck), so the UI thread
//! never blocks on stdout.
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::log::{self, Tally};
use crate::protocol::ProgramMessage;

#[derive(Debug, Clone)]
pub struct Outbox {
    tx: SyncSender<String>,
    dropped: Arc<AtomicU64>,
    tally: Arc<Mutex<Tally>>,
}

impl Outbox {
    /// Starts the writer thread on `out`, with room for `len` messages.
    pub fn start(out: impl Write + Send + 'static, len: usize) -> (Outbox, Option<JoinHandle<()>>) {
        let (tx, rx) = mpsc::sync_channel::<String>(len);
        let writer = std::thread::Builder::new()
            .name("efny-dock stdout".into())
            .spawn(move || write_all(out, rx));
        let outbox = Outbox {
            tx,
            dropped: Arc::default(),
            tally: Arc::default(),
        };
        match writer {
            Ok(handle) => (outbox, Some(handle)),
            // No thread, no host to talk to: messages are dropped, counted.
            Err(e) => {
                log::line(format_args!("could not start the stdout writer: {e}"));
                (outbox, None)
            }
        }
    }

    /// Queues `message` for the host, or drops it if the queue is full.
    pub fn send(&self, message: &ProgramMessage) {
        let line = match message.encode() {
            Ok(line) => line,
            Err(e) => {
                log::once(
                    message.name(),
                    format_args!("did not send a {}: {e}", message.name()),
                );
                return;
            }
        };
        match self.tx.try_send(line) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                let n = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
                let due = self.tally.lock().map(|mut t| t.note()).unwrap_or(false);
                if due {
                    log::line(format_args!(
                        "the host is not reading: dropped {n} message(s), the last a {}",
                        message.name()
                    ));
                }
            }
            // The writer stopped: stdout is closed and the host gone.
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    /// Messages dropped because the host was not reading.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

fn write_all(mut out: impl Write, rx: mpsc::Receiver<String>) {
    for line in rx {
        let written = out
            .write_all(line.as_bytes())
            .and_then(|()| out.write_all(b"\n"))
            .and_then(|()| out.flush());
        if let Err(e) = written {
            // The host closed our stdout: it is gone, and stdin ends next.
            log::line(format_args!("could not write to the host: {e}"));
            return;
        }
    }
}
