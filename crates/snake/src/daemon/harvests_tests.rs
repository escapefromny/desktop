//! `Harvests` with a fake harvest that ends when the test lets it: the
//! wait bound, results kept, `MAX_RUNNING`, and which caller's `on_late`
//! runs for a harvest that ends late (review M1b-5: m4, m5; M1b-6).

use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use futures_lite::future::block_on;

use super::{Got, Harvests, MAX_RUNNING};

/// How long a fake harvest waits for its release at most, so a failed
/// test leaves no thread behind for long.
const HOLD_MAX: Duration = Duration::from_secs(5);
/// A wait that gives up at once.
const SHORT: Duration = Duration::from_millis(20);
/// A wait that sees a harvest end.
const LONG: Duration = Duration::from_secs(3);

/// Fake harvests: each app's ends once `release`d, and is counted.
#[derive(Clone, Default)]
struct Gate {
    released: Arc<(Mutex<HashSet<String>>, Condvar)>,
    calls: Arc<Mutex<HashMap<String, usize>>>,
}

impl Gate {
    fn harvests(&self) -> Harvests {
        let gate = self.clone();
        Harvests::with_runner(Arc::new(move |id: &str| {
            *gate.calls.lock().unwrap().entry(id.into()).or_default() += 1;
            let (lock, cv) = &*gate.released;
            let started = Instant::now();
            let mut released = lock.lock().unwrap();
            while !released.contains(id) && started.elapsed() < HOLD_MAX {
                released = cv.wait_timeout(released, Duration::from_millis(50)).unwrap().0;
            }
            None
        }))
    }

    fn release(&self, id: &str) {
        let (lock, cv) = &*self.released;
        lock.lock().unwrap().insert(id.into());
        cv.notify_all();
    }

    fn calls(&self, id: &str) -> usize {
        self.calls.lock().unwrap().get(id).copied().unwrap_or(0)
    }
}

/// An `on_late` that sends `tag`.
fn tagged(tx: &mpsc::Sender<u32>, tag: u32) -> impl FnOnce() + Send + 'static {
    let tx = tx.clone();
    move || tx.send(tag).unwrap()
}

fn get(h: &Harvests, id: &str, wait: Duration, on_late: impl FnOnce() + Send + 'static) -> Got {
    block_on(h.get(id, wait, on_late))
}

fn pending(got: &Got) -> bool {
    matches!(got, Got::Pending)
}

fn ready(got: &Got) -> bool {
    matches!(got, Got::Ready(None))
}

#[test]
fn a_harvest_within_the_wait_is_ready_and_runs_no_on_late() {
    let gate = Gate::default();
    let h = gate.harvests();
    let (tx, rx) = mpsc::channel();
    gate.release("a");
    assert!(ready(&get(&h, "a", LONG, tagged(&tx, 1))));
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "on_late ran for a harvest in time");
    // Kept: the next focus reads nothing again.
    assert!(ready(&get(&h, "a", SHORT, tagged(&tx, 2))));
    assert_eq!(gate.calls("a"), 1);
}

#[test]
fn a_harvest_that_ends_after_the_wait_runs_on_late() {
    let gate = Gate::default();
    let h = gate.harvests();
    let (tx, rx) = mpsc::channel();
    let started = Instant::now();
    assert!(pending(&get(&h, "a", SHORT, tagged(&tx, 1))));
    assert!(started.elapsed() < Duration::from_secs(1), "the wait is bounded");
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err(), "on_late ran before the harvest ended");
    gate.release("a");
    assert_eq!(rx.recv_timeout(LONG), Ok(1), "on_late never ran");
    assert!(ready(&get(&h, "a", SHORT, tagged(&tx, 2))));
    assert_eq!(gate.calls("a"), 1);
}

#[test]
fn the_last_caller_that_gave_up_gets_on_late() {
    // M1b-6: focus A (its harvest is slow), away and back while it runs.
    // The second FocusChanged joins the running harvest; once it ends, the
    // late MenusChanged is for that focus, not the first.
    let gate = Gate::default();
    let h = gate.harvests();
    let (tx, rx) = mpsc::channel();
    assert!(pending(&get(&h, "a", SHORT, tagged(&tx, 1))));
    assert!(pending(&get(&h, "a", SHORT, tagged(&tx, 2))));
    assert_eq!(gate.calls("a"), 1, "a joined harvest started again");
    gate.release("a");
    assert_eq!(rx.recv_timeout(LONG), Ok(2), "not the latest waiter's on_late");
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "the first waiter's on_late ran too");
}

#[test]
fn a_waiter_that_sees_the_end_leaves_the_earlier_on_late() {
    // The first focus gave up; the second waited long enough and got the
    // harvest, so it needs no MenusChanged, and the first's runs (it finds
    // its focus gone, so it emits nothing).
    let gate = Gate::default();
    let h = Arc::new(gate.harvests());
    let (tx, rx) = mpsc::channel();
    assert!(pending(&get(&h, "a", SHORT, tagged(&tx, 1))));
    let (h2, tx2) = (h.clone(), tx.clone());
    let second = std::thread::spawn(move || ready(&get(&h2, "a", LONG, tagged(&tx2, 2))));
    std::thread::sleep(Duration::from_millis(100));
    gate.release("a");
    assert!(second.join().unwrap(), "the second wait did not see the harvest");
    assert_eq!(rx.recv_timeout(LONG), Ok(1));
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn at_most_max_running_harvests_run_at_once() {
    assert_eq!(MAX_RUNNING, 2);
    let gate = Gate::default();
    let h = gate.harvests();
    let (tx, rx) = mpsc::channel();
    assert!(pending(&get(&h, "a", SHORT, tagged(&tx, 1))));
    assert!(pending(&get(&h, "b", SHORT, tagged(&tx, 2))));
    // A third app is not started: step 5 for this focus, at once, and no
    // on_late (nothing runs for it).
    let started = Instant::now();
    assert!(pending(&get(&h, "c", LONG, tagged(&tx, 3))));
    assert!(started.elapsed() < Duration::from_millis(500), "waited for a harvest never started");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(gate.calls("c"), 0, "a third harvest ran");
    // Once one ends, the next focus of the third app starts it.
    gate.release("a");
    assert_eq!(rx.recv_timeout(LONG), Ok(1));
    gate.release("c");
    assert!(ready(&get(&h, "c", LONG, tagged(&tx, 4))));
    assert_eq!(gate.calls("c"), 1);
    gate.release("b");
    assert_eq!(rx.recv_timeout(LONG), Ok(2));
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "c's on_late ran");
}

#[test]
fn an_unknown_app_is_not_harvested() {
    let gate = Gate::default();
    let h = gate.harvests();
    let (tx, _rx) = mpsc::channel();
    assert!(ready(&get(&h, "", SHORT, tagged(&tx, 1))));
    assert!(ready(&get(&h, "?", SHORT, tagged(&tx, 2))));
    assert_eq!(gate.calls("") + gate.calls("?"), 0);
}
