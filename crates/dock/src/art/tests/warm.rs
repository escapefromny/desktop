//! The fonts looked up at the start: off the caller's thread, and said to
//! be found only once they are. That `warm::fonts` finds the labels' own
//! family is tested on the program itself (`tests/process/steps.rs`), with
//! stand-ins for the desktop's tools: looking the system's fonts up on one
//! more thread here costs the suite much of its room under 2 GiB of
//! address space.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use crate::art::warm::{self, Found};

const WAIT: Duration = Duration::from_secs(20);

#[test]
fn the_fonts_are_said_found_after_the_lookup_returns_and_not_before() {
    let (release, released) = mpsc::channel::<()>();
    let (tell, told) = mpsc::channel::<(bool, Found)>();
    let looked = Arc::new(AtomicBool::new(false));
    let flag = looked.clone();
    let look = move || {
        // Waits for the test, which lets it go only once `by` has returned:
        // a lookup on the caller's thread would never be let go.
        let ok = released.recv_timeout(WAIT).is_ok();
        std::thread::sleep(Duration::from_millis(50));
        flag.store(true, Ordering::SeqCst);
        if ok {
            "Test Sans"
        } else {
            "looked up on the caller's thread"
        }
        .to_string()
    };
    let at_done = looked.clone();
    let done = move |found| {
        let _ = tell.send((at_done.load(Ordering::SeqCst), found));
    };
    let thread = warm::by(look, done).unwrap();
    assert_eq!(thread.thread().name(), Some("efny-dock fonts"));
    assert!(
        told.recv_timeout(Duration::from_millis(100)).is_err(),
        "nothing found while the lookup waits"
    );
    release.send(()).unwrap();
    let (after, found) = told.recv_timeout(WAIT).unwrap();
    assert!(after, "said found before the lookup returned");
    assert_eq!(found.family, "Test Sans");
    assert!(found.took >= Duration::from_millis(50), "{:?}", found.took);
    assert!(found.took < WAIT, "{:?}", found.took);
    thread.join().unwrap();
}
