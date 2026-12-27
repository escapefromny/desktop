//! Single-thread coalescing background writer for live slider GSettings updates.
//!
//! Dragging a slider can produce hundreds of mouse-move events per second, while each
//! `gsettings set` subprocess takes a few milliseconds. This worker keeps only the
//! newest value per key, writes sequentially so updates never race out of order, and
//! tracks pending/in-flight values so stale `gsettings monitor` echoes never snap the
//! knob backward.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::gsettings::Store;

#[derive(Debug, Default)]
struct Shared {
    pending: HashMap<&'static str, i32>,
    in_flight: Option<(&'static str, i32)>,
    closed: bool,
}

/// Asynchronous coalescing writer for integer GSettings keys.
pub struct SliderWriter {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for SliderWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SliderWriter").finish_non_exhaustive()
    }
}

impl SliderWriter {
    /// Spawns a background worker writing updates to `store`.
    pub fn new(store: Store) -> Self {
        Self::with_sink(move |key, value| {
            let _ = store.set_int(key, value);
        })
    }

    fn with_sink<F>(mut write: F) -> Self
    where
        F: FnMut(&'static str, i32) + Send + 'static,
    {
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let bg = Arc::clone(&shared);
        let worker = thread::spawn(move || {
            let (lock, cv) = &*bg;
            loop {
                let next = {
                    let mut state = lock.lock().unwrap();
                    loop {
                        if let Some((&key, &val)) = state.pending.iter().next() {
                            state.pending.remove(key);
                            state.in_flight = Some((key, val));
                            break Some((key, val));
                        }
                        state.in_flight = None;
                        if state.closed {
                            break None;
                        }
                        state = cv.wait(state).unwrap();
                    }
                };
                let Some((key, value)) = next else {
                    break;
                };
                write(key, value);
            }
        });
        Self {
            shared,
            worker: Some(worker),
        }
    }

    /// Queues `value` for `key`, superseding any not-yet-started write for the same key.
    pub fn push(&self, key: &'static str, value: i32) {
        let (lock, cv) = &*self.shared;
        let mut state = lock.lock().unwrap();
        state.pending.insert(key, value);
        cv.notify_one();
    }

    /// Returns the newest queued or currently writing value for `key`, if any.
    pub fn latest(&self, key: &'static str) -> Option<i32> {
        let state = self.shared.0.lock().unwrap();
        if let Some(&val) = state.pending.get(key) {
            return Some(val);
        }
        state.in_flight.filter(|&(k, _)| k == key).map(|(_, v)| v)
    }
}

impl Drop for SliderWriter {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        {
            let mut state = lock.lock().unwrap();
            state.closed = true;
            cv.notify_one();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn coalesces_burst_and_lands_on_final_value() {
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let written = Arc::new(Mutex::new(Vec::new()));
        let sink_log = Arc::clone(&written);

        let writer = SliderWriter::with_sink(move |key, val| {
            let mut log = sink_log.lock().unwrap();
            let first = log.is_empty();
            log.push((key, val));
            drop(log);
            if first {
                let _ = started_tx.send(());
                let _ = release_rx.recv();
            }
        });

        writer.push("dock-icon-size", 50);
        started_rx.recv().unwrap();
        assert_eq!(writer.latest("dock-icon-size"), Some(50));

        // Burst while the first write is in flight collapses to the newest value.
        for v in [52, 56, 60, 64] {
            writer.push("dock-icon-size", v);
        }
        assert_eq!(writer.latest("dock-icon-size"), Some(64));

        release_tx.send(()).unwrap();
        drop(writer);

        assert_eq!(
            *written.lock().unwrap(),
            vec![("dock-icon-size", 50), ("dock-icon-size", 64)]
        );
    }
}
