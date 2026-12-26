//! The runner driven tick by tick: every failure ends focused.

use std::fs;
use std::time::Duration;

use super::harness::{Harness, append};
use super::*;
use crate::error::Rejection;
use crate::fixtures::{self, ALL, stamped};

use FocusSource::{External, Watcher};

#[test]
fn only_stale_logs_fail_to_focused_once() {
    for f in &ALL {
        let mut h = Harness::new("stale-only");
        h.focus.set(false, Watcher);
        h.changes();
        let log = h.start(
            f,
            10,
            f.server_argv,
            &stamped("2026-11-25T20:00:00", "leaving screen"),
        );
        h.tick();
        h.tick();
        assert!(h.focus.has_focus());
        let events = h.events();
        assert_eq!(events.len(), 1, "{:?}", f.product);
        let WatchEvent::Failed(WatchError::NoUsableLog { rejected }) = &events[0] else {
            panic!("{events:?}");
        };
        assert!(rejected.contains(&(
            log,
            Rejection::Stale {
                age: Duration::from_secs(16 * 3600)
            }
        )));
    }
}

#[test]
fn no_readable_log_fails_to_focused() {
    for f in &ALL {
        let mut h = Harness::new("missing");
        let log = h.start(f, 10, f.server_argv, "");
        fs::remove_file(&log).unwrap();
        h.tick();
        assert!(h.focus.has_focus());
        let events = h.events();
        let [WatchEvent::Failed(WatchError::NoUsableLog { rejected })] = &events[..] else {
            panic!("{events:?}");
        };
        assert!(
            rejected.iter().all(|(_, r)| *r == Rejection::Missing),
            "{rejected:?}"
        );
    }
}

#[test]
fn a_read_error_while_following_restores_focus() {
    let f = &fixtures::INPUT_LEAP;
    let mut h = Harness::new("read-error");
    let log = h.start(f, 10, f.server_argv, f.server_start);
    h.tick();
    append(&log, f.leave);
    h.poll();
    assert!(!h.focus.has_focus());
    fs::rename(&log, log.with_extension("log.1")).unwrap();
    fs::write(&log, f.enter).unwrap();
    fs::set_permissions(&log, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    h.poll();
    assert!(h.focus.has_focus());
    assert!(matches!(
        h.events()[..],
        [_, WatchEvent::Failed(WatchError::Follow { .. })]
    ));
}

#[test]
fn the_read_error_is_reported_as_a_follow_failure() {
    let f = &fixtures::BARRIER;
    let mut h = Harness::new("read-error-event");
    let log = h.start(f, 10, f.server_argv, f.server_start);
    h.tick();
    h.events();
    fs::rename(&log, log.with_extension("log.1")).unwrap();
    fs::write(&log, "").unwrap();
    fs::set_permissions(&log, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    h.poll();
    let events = h.events();
    assert!(
        matches!(&events[..], [WatchEvent::Failed(WatchError::Follow { path, .. })] if *path == log),
        "{events:?}"
    );
}

#[test]
fn an_unreadable_proc_root_fails_to_focused() {
    let f = &fixtures::BARRIER;
    let mut h = Harness::new("proc-error");
    h.start(
        f,
        10,
        f.server_argv,
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    assert!(!h.focus.has_focus());
    fs::remove_dir_all(h.s.join("proc")).unwrap();
    h.tick();
    h.tick();
    assert!(h.focus.has_focus());
    let events = h.events();
    assert!(matches!(
        events[..],
        [
            WatchEvent::Following { .. },
            WatchEvent::Failed(WatchError::ProcScan { .. })
        ]
    ));
}

#[test]
fn an_inotify_error_restores_focus() {
    let f = &fixtures::DESKFLOW_1_27;
    let mut h = Harness::new("inotify-error");
    h.start(
        f,
        10,
        f.server_argv,
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    assert!(!h.focus.has_focus());
    h.runner
        .activity(Err(notify::Error::generic("queue overflow")));
    assert!(h.focus.has_focus());
    assert!(matches!(
        h.events()[..],
        [_, WatchEvent::Failed(WatchError::Inotify { .. })]
    ));
}

#[test]
fn server_exit_restores_focus_unless_an_external_write_came_later() {
    let f = &fixtures::BARRIER;
    let mut h = Harness::new("exit");
    h.start(
        f,
        10,
        f.server_argv,
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    h.s.exit("proc", 10);
    h.tick();
    assert!(h.focus.has_focus());
    assert!(matches!(
        h.events()[..],
        [WatchEvent::Following { .. }, WatchEvent::Idle]
    ));

    h.start(
        f,
        11,
        f.server_argv,
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    h.focus.set(false, External);
    h.s.exit("proc", 11);
    h.tick();
    assert!(!h.focus.has_focus());
}

#[test]
fn recovery_after_a_failure_is_reported() {
    let f = &fixtures::SYNERGY;
    let mut h = Harness::new("recover");
    let log = h.start(f, 10, f.server_argv, "");
    fs::remove_file(&log).unwrap();
    h.tick();
    fs::write(&log, f.server_start).unwrap();
    h.tick();
    let events = h.events();
    assert!(
        matches!(&events[..], [WatchEvent::Failed(_), WatchEvent::Following { log: l, .. }] if *l == log)
    );
}

#[test]
fn shutdown_restores_the_watchers_off() {
    let f = &fixtures::BARRIER;
    let mut h = Harness::new("shutdown");
    h.start(
        f,
        10,
        f.server_argv,
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    h.runner.shutdown();
    assert!(h.focus.has_focus());
}
