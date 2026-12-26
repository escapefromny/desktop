//! The runner driven tick by tick: following, roles and log choice.

use std::fs::{self, OpenOptions};

use super::harness::{Harness, append, following};
use super::*;
use crate::fixtures::{self, ALL, stamped};

use FocusSource::Watcher;

#[test]
fn leaving_and_entering_lines_toggle_focus_for_every_product() {
    for f in &ALL {
        let mut h = Harness::new("toggle");
        let log = h.start(f, 10, f.server_argv, f.server_start);
        h.tick();
        assert_eq!(h.events(), [following(f, 10, &log)], "{:?}", f.product);
        assert!(h.focus.has_focus());
        append(&log, f.leave);
        h.poll();
        assert!(!h.focus.has_focus(), "{:?}", f.product);
        append(&log, f.enter);
        h.tick();
        assert!(h.focus.has_focus(), "{:?}", f.product);
        assert_eq!(
            h.changes(),
            [(false, Watcher), (true, Watcher)],
            "{:?}",
            f.product
        );
        assert!(h.events().is_empty());
    }
}

#[test]
fn a_client_role_process_leaves_focus_on_for_every_product() {
    for f in &ALL {
        let mut h = Harness::new("client");
        let text = format!("{}{}", f.server_start, f.leave);
        let log = h.start(f, 20, f.client_argv, &text);
        h.tick();
        append(&log, f.leave);
        h.tick();
        h.poll();
        assert!(h.focus.has_focus(), "{:?}", f.product);
        assert!(h.changes().is_empty());
        assert_eq!(h.events(), [WatchEvent::Client { product: f.product }]);
    }
}

#[test]
fn the_current_state_comes_from_the_tail_at_attach() {
    for f in &ALL {
        let mut h = Harness::new("tail-state");
        h.start(
            f,
            10,
            f.server_argv,
            &format!("{}{}", f.server_start, f.leave),
        );
        h.tick();
        assert!(!h.focus.has_focus(), "{:?}", f.product);
        assert_eq!(h.changes(), [(false, Watcher)]);
    }
}

#[test]
fn a_tail_ending_in_entering_attaches_focused() {
    let f = &fixtures::BARRIER;
    let mut h = Harness::new("tail-enter");
    h.start(
        f,
        10,
        f.server_argv,
        &format!("{}{}{}", f.server_start, f.leave, f.enter),
    );
    h.tick();
    assert!(h.focus.has_focus());
    assert!(h.changes().is_empty());
}

#[test]
fn leaving_before_a_server_restart_does_not_count() {
    let f = &fixtures::SYNERGY;
    let mut h = Harness::new("tail-restart");
    let text = format!("{}{}{}", f.server_start, f.leave, f.server_start);
    h.start(f, 10, f.server_argv, &text);
    h.tick();
    assert!(h.focus.has_focus());
}

#[test]
fn stale_logs_are_ignored_and_the_most_recent_chosen_for_every_product() {
    for f in &ALL {
        let mut h = Harness::new("stale");
        let stale = stamped("2026-11-26T03:00:00", "entering screen");
        h.start(f, 10, f.server_argv, &stale);
        // A second server of the same product logging to a fresh file.
        let fresh_path = h.s.join(&format!("logs/fresh-{}.log", f.product.name()));
        fs::create_dir_all(fresh_path.parent().unwrap()).unwrap();
        fs::write(&fresh_path, f.server_start).unwrap();
        let mut argv = f.server_argv.to_vec();
        argv.extend(["--log", fresh_path.to_str().unwrap()]);
        h.s.process("proc", 11, &argv);
        h.tick();
        assert_eq!(
            h.events(),
            [following(f, 11, &fresh_path)],
            "{:?}",
            f.product
        );
    }
}

#[test]
fn deskflow_and_synergy_default_paths_are_ranked_by_newest_entry() {
    let mut h = Harness::new("defaults");
    h.s.write(
        "home/deskflow.log",
        &stamped("2026-11-26T11:00:00", "older"),
    );
    let newer = h.s.write(
        "home/.local/state/Deskflow/deskflow.log",
        fixtures::DESKFLOW_1_27.server_start,
    );
    h.s.write(
        "home/.config/Synergy/synergy.log",
        &stamped("2026-11-26T02:00:00", "stale"),
    );
    h.s.write(
        "root/var/log/synergy.log",
        &stamped("2026-11-26T11:20:00", "older"),
    );
    h.s.process("proc", 5, &["deskflow-core", "server"]);
    h.s.process("proc", 6, &["synergys"]);
    h.tick();
    assert_eq!(h.events(), [following(&fixtures::DESKFLOW_1_27, 5, &newer)]);
}

#[test]
fn rotation_and_truncation_are_followed_for_every_product() {
    for f in &ALL {
        let mut h = Harness::new("rotate");
        let log = h.start(f, 10, f.server_argv, f.server_start);
        h.tick();
        fs::rename(&log, log.with_extension("log.1")).unwrap();
        fs::write(&log, f.leave).unwrap();
        h.poll();
        assert!(!h.focus.has_focus(), "rotation {:?}", f.product);
        OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&log)
            .unwrap();
        h.poll();
        append(&log, f.enter);
        h.poll();
        assert!(h.focus.has_focus(), "truncation {:?}", f.product);
        assert_eq!(h.changes(), [(false, Watcher), (true, Watcher)]);
    }
}

#[test]
fn a_server_turning_client_detaches() {
    let f = &fixtures::DESKFLOW_1_24;
    let mut h = Harness::new("to-client");
    h.start(
        f,
        10,
        f.server_argv,
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    h.s.process("proc", 10, f.client_argv);
    h.tick();
    assert!(h.focus.has_focus());
    assert!(matches!(h.events()[..], [_, WatchEvent::Client { .. }]));
}

#[test]
fn an_unknown_role_needs_a_started_server_line() {
    let f = &fixtures::DESKFLOW_1_24;
    let mut h = Harness::new("unknown-role");
    h.start(
        f,
        10,
        &["deskflow-core", "--settings", "/x"],
        &format!("{}{}", f.server_start, f.leave),
    );
    h.tick();
    assert!(!h.focus.has_focus());

    let g = &fixtures::DESKFLOW_1_27;
    let mut h = Harness::new("unknown-role-none");
    h.start(
        g,
        10,
        &["deskflow-core"],
        &format!("{}{}", g.server_start, g.leave),
    );
    h.tick();
    assert!(h.focus.has_focus());
    assert!(
        h.events().is_empty(),
        "an unconfirmed server is idle, not a failure"
    );
}

#[test]
fn activity_for_other_files_is_ignored_and_without_a_session_is_harmless() {
    let f = &fixtures::BARRIER;
    let mut h = Harness::new("activity");
    h.runner
        .activity(Ok(notify::Event::new(notify::EventKind::Any)));
    let log = h.start(f, 10, f.server_argv, f.server_start);
    h.tick();
    append(&log, f.leave);
    let other = notify::Event::new(notify::EventKind::Any).add_path(h.s.join("logs/other.log"));
    h.runner.activity(Ok(other));
    assert!(h.focus.has_focus());
    h.runner
        .activity(Ok(notify::Event::new(notify::EventKind::Any).add_path(log)));
    assert!(!h.focus.has_focus());
}
