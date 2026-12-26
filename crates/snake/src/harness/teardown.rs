//! Teardown in the order harness.md gives; never panics.

use std::process::Child;
use std::time::{Duration, Instant};

use super::{procs, Harness};

const TERM: i32 = libc::SIGTERM;
const KILL: i32 = libc::SIGKILL;

fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

/// TERM one child, KILL it after `limit`, and reap it.
pub(super) fn stop_child(child: &mut Child, limit: Duration) {
    if child.try_wait().ok().flatten().is_none() {
        procs::kill(child.id() as i32, TERM);
        if !wait_for(limit, || child.try_wait().ok().flatten().is_some()) {
            let _ = child.kill();
        }
    }
    let _ = child.wait();
}

fn reap(h: &mut Harness) {
    for c in h
        .apps
        .iter_mut()
        .chain(h.daemons.iter_mut().map(|(_, c)| c))
    {
        let _ = c.try_wait();
    }
}

/// Returns the problems found; empty means clean.
pub(super) fn run(h: &mut Harness) -> Vec<String> {
    h.down = true;
    let mut problems = Vec::new();
    // 0. The isolation check (harness.md), while everything is still up,
    //    so every harness test proves it, not only the self-tests.
    if !h.pids().is_empty() {
        if let Err(e) = h.check_isolation() {
            problems.push(format!("ISOLATION: {e}"));
        }
    }
    // 1. The apps first, so they exit before their display and buses.
    for app in &h.apps {
        procs::kill(app.id() as i32, TERM);
    }
    let apps_done = |h: &mut Harness| {
        h.apps
            .iter_mut()
            .all(|c| c.try_wait().ok().flatten().is_some())
    };
    wait_for(Duration::from_secs(2), || apps_done(h));
    // 2. The whole group (daemons, a11y bus, registry, shell, leftovers).
    let pgid = h.pgid;
    if pgid > 0 {
        procs::kill_group(pgid, TERM);
        if !wait_for(Duration::from_secs(3), || {
            reap(h);
            procs::group(pgid).is_empty()
        }) {
            procs::kill_group(pgid, KILL);
            wait_for(Duration::from_secs(1), || {
                reap(h);
                procs::group(pgid).is_empty()
            });
        }
    }
    // 3. Processes that left the group (ibus-daemon calls setsid) still
    //    carry the marker in their environment.
    let marker = h.marker();
    let left = procs::marked(&marker);
    if !left.is_empty() {
        for p in &left {
            procs::kill(p.pid, TERM);
        }
        if !wait_for(Duration::from_secs(3), || procs::marked(&marker).is_empty()) {
            for p in procs::marked(&marker) {
                procs::kill(p.pid, KILL);
            }
            wait_for(Duration::from_secs(1), || procs::marked(&marker).is_empty());
        }
    }
    // 4. Reap our direct children.
    for c in h
        .apps
        .iter_mut()
        .chain(h.daemons.iter_mut().map(|(_, c)| c))
    {
        let _ = c.kill();
        let _ = c.wait();
    }
    // 5. Verify.
    for p in procs::group(pgid).into_iter().chain(procs::marked(&marker)) {
        problems.push(format!("left running: {} [{}] {}", p.pid, p.state, p.cmd));
    }
    // 6. $S, which only the harness created.
    if let Err(e) = std::fs::remove_dir_all(&h.dir) {
        problems.push(format!("removing {}: {e}", h.dir.display()));
    }
    // 7. Crash reports.
    for r in h.crash.new_reports() {
        problems.push(format!("NEW CRASH REPORT {r}"));
    }
    problems
}
