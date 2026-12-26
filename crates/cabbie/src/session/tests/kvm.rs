//! The KVM watcher as the session runs it: a Barrier server's log turning
//! screen focus off and on, D-Bus writes winning when they come last, and
//! the watcher started and stopped with `screen_focus.watch`.

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use cabbie_kvm::{Clock, ScreenFocus, TimeZone, WatcherConfig};

use super::*;
use crate::session::kvm::Kvm;

/// 2026-11-26T12:00:00Z, a minute after the fixture log's newest line.
#[derive(Debug)]
struct Noon;

impl Clock for Noon {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_795_694_400)
    }
}

const SERVER: &str = "\
[2026-11-26T11:58:00] NOTE: started server (IPv4/IPv6), waiting for clients
[2026-11-26T11:59:00] NOTE: client \"mini\" has connected
";

/// A `barriers` process logging to `barrier.log` in `dir`, as the
/// watcher sees it through a fake `/proc`.
fn barrier(dir: &Dir) -> WatcherConfig {
    let log = dir.write("barrier.log", SERVER);
    let argv = format!("/usr/bin/barriers\0-f\0--log\0{}\0", log.display());
    dir.write("proc/4242/cmdline", &argv);
    let mut config = WatcherConfig::new(dir.join("home"));
    config.proc_root = dir.join("proc");
    config.root = dir.path.clone();
    config.clock = Arc::new(Noon);
    config.time_zone = TimeZone::UTC;
    config.rescan_interval = Duration::from_millis(100);
    config
}

fn append(dir: &Dir, line: &str) {
    let mut f = OpenOptions::new()
        .append(true)
        .open(dir.join("barrier.log"))
        .unwrap();
    writeln!(f, "{line}").unwrap();
}

#[test]
fn the_watchers_log_drives_screen_focus_and_the_engine() {
    let logs = Dir::new("kvm");
    let mut rig = Rig::start(Options {
        settings: Some(String::new()),
        files: vec![keymap("one", "{}", "\"Cmd-K\" = \"F9\"")],
        devices: kbd(),
        kvm: Some(barrier(&logs)),
        ..Options::default()
    });
    assert!(rig.status().engine.screen_focus);
    append(&logs, "[2026-11-26T11:59:30] INFO: leaving screen");
    while rig.status().engine.screen_focus {
        rig.signals.next();
    }
    let keys = rig.cmd("K");
    assert!(
        !presses(&keys, "F9") && presses(&keys, "K"),
        "passes through: {keys:?}"
    );
    // A D-Bus write after the watcher's wins.
    let n = rig.count(|rig| {
        rig.call("SetScreenFocus", &(true,)).unwrap();
    });
    assert_eq!(n, 1);
    assert!(presses(&rig.cmd("K"), "F9"));
    // And the watcher's next write wins again.
    append(
        &logs,
        "[2026-11-26T11:59:40] INFO: switch from \"tc\" to \"mini\"",
    );
    append(&logs, "[2026-11-26T11:59:41] INFO: leaving screen");
    while rig.status().engine.screen_focus {
        rig.signals.next();
    }
    append(&logs, "[2026-11-26T11:59:50] INFO: entering screen");
    while !rig.status().engine.screen_focus {
        rig.signals.next();
    }
    assert!(presses(&rig.cmd("K"), "F9"));
}

#[test]
fn kvm_starts_and_stops_with_the_setting_and_stopping_restores_focus() {
    let logs = Dir::new("kvm-apply");
    let (focus, changes) = ScreenFocus::new();
    let log: cabbie_dbus::Log = Arc::new(|_| {});
    let mut kvm = Kvm::new(barrier(&logs), focus.clone(), log);
    kvm.apply(false);
    assert!(!kvm.running());
    kvm.apply(true);
    kvm.apply(true);
    assert!(kvm.running());
    append(&logs, "[2026-11-26T11:59:30] INFO: leaving screen");
    let off = changes.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(!off.has_focus);
    kvm.apply(false);
    assert!(!kvm.running());
    let on = changes.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        on.has_focus,
        "a stopped watcher never leaves the screen unfocused"
    );
    assert!(focus.has_focus());
    kvm.stop();
}
