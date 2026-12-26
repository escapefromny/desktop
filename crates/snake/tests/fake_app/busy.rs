//! Shared by the busy-app tests (S1-9, S1-12): an app that blocks its
//! whole connection must not hold up the bar for longer than one bounded
//! wait, and must get its menus back once it answers again.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::Value as Json;

use super::client::{top_ids, Client, Window};
use super::Log;

/// How long a blocked call keeps the app busy.
pub const BUSY_MS: u64 = 1500;
/// One 250 ms wait plus margin, well under one busy call.
pub const BOUND: Duration = Duration::from_millis(450);
/// The frame's baseline menus: what a busy app's bar shows.
pub const BARE: [&str; 6] = ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"];

pub fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed())
}

/// Focuses `window` until the app, no longer busy, has answered the calls
/// queued meanwhile and its menus are back in the frame.
pub fn focus_until_answered(c: &Client, window: &Window) -> Json {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let reply = c.focus(window);
        if top_ids(&reply).len() > BARE.len() {
            return reply;
        }
        assert!(Instant::now() < deadline, "the app's menus never came back: {reply}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Opens `id` until the app, no longer busy, fills it in.
pub fn open_until_answered(c: &Client, id: &str) -> Vec<Json> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let items = c.open(id);
        if !items.is_empty() {
            return items;
        }
        assert!(Instant::now() < deadline, "{id} never filled in again");
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn logged(log: &Log, prefix: &str) -> Vec<String> {
    log.lock().unwrap().iter().filter(|l| l.starts_with(prefix)).cloned().collect()
}

/// The groups named by an org.gtk.Menus log line such as "Start [0, 1]".
fn groups(line: &str, verb: &str) -> Option<Vec<u32>> {
    let list = line.strip_prefix(verb)?.strip_prefix(" [")?.strip_suffix(']')?;
    Some(list.split(", ").filter(|g| !g.is_empty()).map(|g| g.parse().unwrap()).collect())
}

/// For each group, how many Starts and how many Ends name it.
pub fn start_end_counts(log: &[String]) -> BTreeMap<u32, (usize, usize)> {
    let mut counts: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    for line in log {
        for g in groups(line, "Start").unwrap_or_default() {
            counts.entry(g).or_default().0 += 1;
        }
        for g in groups(line, "End").unwrap_or_default() {
            counts.entry(g).or_default().1 += 1;
        }
    }
    counts
}

/// Waits until every group snake started on the app was ended as often as
/// it was started: no Start, given up on or not, leaves snake subscribed.
pub fn wait_every_start_ended(log: &Log) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let lines = log.lock().unwrap().clone();
        let counts = start_end_counts(&lines);
        if counts.values().all(|(s, e)| s == e) {
            return;
        }
        assert!(Instant::now() < deadline, "a Start was never ended: {counts:?} in {lines:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

