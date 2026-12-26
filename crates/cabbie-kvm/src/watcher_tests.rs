//! The real thread with real inotify on temp files. Every wait is on a
//! channel the watcher writes to; the timeout is only a safety bound.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use super::*;
use crate::clock::FixedClock;
use crate::fixtures::{self, Fixture, zone};
use crate::focus::FocusChange;
use crate::testutil::Scratch;

const BOUND: Duration = Duration::from_secs(10);

fn config(s: &Scratch, rescan: Duration) -> WatcherConfig {
    fs::create_dir_all(s.join("proc")).unwrap();
    fs::create_dir_all(s.join("home")).unwrap();
    WatcherConfig {
        proc_root: s.join("proc"),
        home: s.join("home"),
        root: s.join("root"),
        clock: Arc::new(FixedClock::at(fixtures::NOW)),
        time_zone: zone(),
        rescan_interval: rescan,
    }
}

fn server(s: &Scratch, f: &Fixture, pid: u32, log: &str) -> PathBuf {
    let path = s.join(&format!("logs/{pid}.log"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, log).unwrap();
    let mut argv = f.server_argv.to_vec();
    argv.extend(["--log", path.to_str().unwrap()]);
    s.process("proc", pid, &argv);
    path
}

fn append(path: &Path, text: &str) {
    OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
}

fn next_change(rx: &Receiver<FocusChange>) -> (bool, FocusSource) {
    let c = rx
        .recv_timeout(BOUND)
        .expect("no focus change within the bound");
    (c.has_focus, c.source)
}

fn next_event(rx: &Receiver<WatchEvent>) -> WatchEvent {
    rx.recv_timeout(BOUND)
        .expect("no watcher event within the bound")
}

#[test]
fn inotify_drives_focus_across_rotation_and_truncation() {
    let s = Scratch::new("thread-follow");
    // A rescan interval longer than the bound: only inotify can deliver.
    let cfg = config(&s, Duration::from_secs(3600));
    let f = &fixtures::BARRIER;
    let log = server(&s, f, 10, f.server_start);
    let (focus, changes) = ScreenFocus::new();
    let (watcher, events) = KvmWatcher::spawn(cfg, focus.clone()).unwrap();
    assert!(matches!(
        next_event(&events),
        WatchEvent::Following { pid: 10, .. }
    ));

    append(&log, f.leave);
    assert_eq!(next_change(&changes), (false, FocusSource::Watcher));

    fs::rename(&log, log.with_extension("log.1")).unwrap();
    fs::write(&log, f.enter).unwrap();
    assert_eq!(next_change(&changes), (true, FocusSource::Watcher));

    // Shorter than what was read, so the truncation shows however the
    // inotify events coalesce (see `follow.rs` on refilled truncations).
    OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&log)
        .unwrap();
    append(&log, "[2026-11-26T11:40:00] INFO: leaving screen\n");
    assert_eq!(next_change(&changes), (false, FocusSource::Watcher));

    watcher.stop();
    assert_eq!(next_change(&changes), (true, FocusSource::Watcher));
    assert!(focus.has_focus());
}

#[test]
fn rescans_notice_a_server_exiting() {
    let s = Scratch::new("thread-exit");
    let cfg = config(&s, Duration::from_millis(20));
    let f = &fixtures::INPUT_LEAP;
    server(&s, f, 10, &format!("{}{}", f.server_start, f.leave));
    let (focus, changes) = ScreenFocus::new();
    let (watcher, events) = KvmWatcher::spawn(cfg, focus.clone()).unwrap();
    assert!(matches!(next_event(&events), WatchEvent::Following { .. }));
    assert_eq!(next_change(&changes), (false, FocusSource::Watcher));
    s.exit("proc", 10);
    assert_eq!(next_event(&events), WatchEvent::Idle);
    assert_eq!(next_change(&changes), (true, FocusSource::Watcher));
    drop(watcher);
}

#[test]
fn a_failing_watcher_reports_once_and_keeps_focus_on() {
    let s = Scratch::new("thread-fail");
    let cfg = config(&s, Duration::from_millis(10));
    s.process("proc", 10, &["/usr/bin/synergys"]);
    let (focus, changes) = ScreenFocus::new();
    let (watcher, events) = KvmWatcher::spawn(cfg, focus.clone()).unwrap();
    assert!(matches!(
        next_event(&events),
        WatchEvent::Failed(WatchError::NoUsableLog { .. })
    ));
    // Many rescans later the failure is still reported only once: a fresh
    // log arriving is the next event.
    let log = s.write(
        "home/.config/Synergy/synergy.log",
        fixtures::SYNERGY.server_start,
    );
    assert_eq!(
        next_event(&events),
        WatchEvent::Following {
            product: Product::Synergy,
            pid: 10,
            log
        }
    );
    watcher.stop();
    assert!(focus.has_focus());
    assert!(changes.try_iter().next().is_none());
}

#[test]
fn stopping_an_idle_watcher_and_dropping_it_are_clean() {
    let s = Scratch::new("thread-idle");
    let (focus, changes) = ScreenFocus::new();
    let (watcher, events) = KvmWatcher::spawn(config(&s, Duration::from_millis(5)), focus).unwrap();
    watcher.stop();
    assert!(events.try_iter().next().is_none());
    assert!(changes.try_iter().next().is_none());
    let (focus, _changes) = ScreenFocus::new();
    let (watcher, _events) = KvmWatcher::spawn(config(&s, Duration::from_secs(60)), focus).unwrap();
    drop(watcher);
}

#[test]
fn an_external_off_survives_the_watcher_stopping() {
    let s = Scratch::new("thread-external");
    let (focus, changes) = ScreenFocus::new();
    let (watcher, _events) =
        KvmWatcher::spawn(config(&s, Duration::from_secs(60)), focus.clone()).unwrap();
    focus.set(false, FocusSource::External);
    watcher.stop();
    assert!(!focus.has_focus());
    assert_eq!(next_change(&changes), (false, FocusSource::External));
}

#[test]
fn a_panicking_thread_restores_focus_and_reports() {
    let (focus, changes) = ScreenFocus::new();
    let (tx, events) = mpsc::channel();
    let guard = Guard {
        focus: focus.clone(),
        events: tx,
    };
    let inner = focus.clone();
    let result = thread::spawn(move || {
        let _guard = guard;
        inner.set(false, FocusSource::Watcher);
        panic!("watcher bug");
    })
    .join();
    assert!(result.is_err());
    assert!(focus.has_focus());
    assert_eq!(next_change(&changes), (false, FocusSource::Watcher));
    assert_eq!(next_change(&changes), (true, FocusSource::Watcher));
    assert_eq!(
        next_event(&events),
        WatchEvent::Failed(WatchError::Panicked)
    );
}

#[test]
fn the_default_config_watches_the_real_system() {
    let cfg = WatcherConfig::new(PathBuf::from("/home/me"));
    assert_eq!(cfg.proc_root, PathBuf::from("/proc"));
    assert_eq!(cfg.root, PathBuf::from("/"));
    assert_eq!(cfg.home, PathBuf::from("/home/me"));
    assert_eq!(cfg.rescan_interval, Duration::from_secs(2));
}
