//! Device threads that can be stopped without waiting on them for long.
//!
//! A device thread stops as soon as its [`Reader`](super::Reader) is
//! dropped, and the daemon waits for it: it releases the device's grab
//! and closes it, so the next open or a replug finds the device free. But
//! the daemon's thread must never hang on a reader. In 0.1.0 a reader whose
//! grabbed device went away blocked for good while closing it, and the
//! daemon, joining it, blocked with it: keys stopped, the device stayed in
//! `Status`, and SIGTERM could not stop cabbie (B1, B2 in the cabbie-0.1.1
//! plan). So the wait is bounded: a thread that has not ended within
//! [`STOP_TIMEOUT`] is left to end on its own, and the daemon goes on.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// How long dropping a [`Reader`](super::Reader) waits for its thread.
/// Stopping takes microseconds: the thread is woken by its pipe, and closes
/// its device.
pub const STOP_TIMEOUT: Duration = Duration::from_millis(500);

/// A thread that says when it has ended.
#[derive(Debug)]
pub struct Worker {
    thread: JoinHandle<()>,
    /// Disconnected once the thread has ended, panicking or not.
    done: Receiver<()>,
}

impl Worker {
    /// Runs `f` on a thread named `name`.
    pub fn spawn(name: String, f: impl FnOnce() + Send + 'static) -> io::Result<Worker> {
        let (done_tx, done) = mpsc::channel::<()>();
        let thread = thread::Builder::new().name(name).spawn(move || {
            // Dropped when `f` returns or unwinds.
            let _done = done_tx;
            f();
        })?;
        Ok(Worker { thread, done })
    }

    /// Waits for the thread to end, at most `timeout`, and joins it if it
    /// did. Returns whether it ended; one that did not is left running.
    pub fn stop(self, timeout: Duration) -> bool {
        match self.done.recv_timeout(timeout) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                // A panic on the thread was reported where it happened.
                let _ = self.thread.join();
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    #[test]
    fn a_thread_that_ends_is_joined() {
        let ran = Arc::new(AtomicBool::new(false));
        let r = ran.clone();
        let w = Worker::spawn("t-ends".into(), move || r.store(true, Ordering::SeqCst)).unwrap();
        assert!(w.stop(Duration::from_secs(10)));
        assert!(ran.load(Ordering::SeqCst), "joined after it ran");
    }

    #[test]
    fn a_thread_that_ends_later_is_waited_for() {
        let (tx, rx) = mpsc::channel::<()>();
        let w = Worker::spawn("t-later".into(), move || {
            let _ = rx.recv();
        })
        .unwrap();
        let releaser = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            drop(tx);
        });
        assert!(w.stop(Duration::from_secs(10)));
        releaser.join().unwrap();
    }

    #[test]
    fn a_thread_that_does_not_end_is_left_after_the_timeout() {
        let (tx, rx) = mpsc::channel::<()>();
        let (ended_tx, ended) = mpsc::channel();
        let w = Worker::spawn("t-stuck".into(), move || {
            let _ = rx.recv();
            let _ = ended_tx.send(());
        })
        .unwrap();
        let timeout = Duration::from_millis(100);
        let start = Instant::now();
        assert!(!w.stop(timeout));
        let waited = start.elapsed();
        assert!(waited >= timeout, "{waited:?}");
        assert!(waited < Duration::from_secs(5), "{waited:?}");
        // Left running, not killed: it still ends once it can.
        drop(tx);
        ended.recv_timeout(Duration::from_secs(10)).unwrap();
    }

    #[test]
    fn a_thread_that_panicked_has_ended() {
        let w = Worker::spawn("t-panics".into(), || panic!("on purpose")).unwrap();
        assert!(w.stop(Duration::from_secs(10)));
    }

    #[test]
    fn the_thread_gets_its_name() {
        let (tx, rx) = mpsc::channel();
        let w = Worker::spawn("cabbie-dev-7".into(), move || {
            let _ = tx.send(thread::current().name().map(str::to_owned));
        })
        .unwrap();
        assert!(w.stop(Duration::from_secs(10)));
        assert_eq!(rx.recv().unwrap().as_deref(), Some("cabbie-dev-7"));
    }
}
