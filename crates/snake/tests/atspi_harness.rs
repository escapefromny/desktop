//! Self-tests of the headless harness (tests/atspi_support): isolation from
//! the desktop, clean teardown, and the GTK3-on-broadwayd variant G1 needs.
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test atspi_harness -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::{AtspiClient, WindowInfo};
use atspi_support::{a11y, enabled, make_scratch, procs, Display, Harness, APP_ID, TITLE};

fn check_up_and_down(display: Display, toolkit: &str) {
    let Some(mut h) = Harness::start(display) else {
        return;
    };
    let f = h.spawn_fixture(toolkit);
    eprintln!("{toolkit}: frame after {:?}", f.ready_after);
    let report = h
        .check_isolation()
        .unwrap_or_else(|e| panic!("isolation:\n{e}"));
    eprintln!("isolation: {report}");
    assert!(!a11y::status(&h.session(), "IsEnabled").unwrap());
    // Every process of ours carries the marker and no desktop address.
    let pids = h.pids();
    assert!(pids.len() >= 5, "{pids:?}");
    let marker = h.marker();
    for pid in &pids {
        let env = procs::environ(*pid);
        assert!(env.contains(&marker), "pid {pid} lacks the marker");
        // No core dumps, also for processes the harness did not spawn
        // itself (registryd, ibus): the limit is inherited.
        let limits = std::fs::read_to_string(format!("/proc/{pid}/limits")).unwrap_or_default();
        let core = limits
            .lines()
            .find(|l| l.starts_with("Max core file size"))
            .unwrap_or("");
        assert!(
            core.split_whitespace().skip(4).take(2).all(|v| v == "0"),
            "pid {pid}: {core}"
        );
        assert!(
            !env.iter().any(|e| e.contains("/run/user/")),
            "pid {pid}: {env:?}"
        );
    }
    let dir = h.dir.clone();
    h.shutdown().unwrap();
    assert!(!dir.exists());
    let left: Vec<_> = pids
        .iter()
        .filter(|p| std::path::Path::new(&format!("/proc/{p}")).exists())
        .collect();
    // A pid may be reused by an unrelated process; check it is not ours.
    for p in left {
        assert!(
            !procs::environ(*p).contains(&marker),
            "pid {p} survived teardown"
        );
    }
}

#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn shell_harness_is_isolated_and_tears_down_clean() {
    if enabled() {
        check_up_and_down(Display::Shell, "gtk4");
    }
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn broadway_gtk3_harness_is_isolated_and_tears_down_clean() {
    if enabled() {
        check_up_and_down(Display::Broadway, "gtk3");
    }
}

/// GTK3 frames have no Action interface and their buttons list `click`
/// only: the client finds the frame and reports no menu actions (GTK3
/// menus are G1's in-tree nodes, not GActions).
#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn gtk3_frame_maps_and_lists_no_gactions() {
    if !enabled() {
        return;
    }
    let Some(mut h) = Harness::start(Display::Broadway) else {
        return;
    };
    let f = h.spawn_fixture("gtk3");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let s = zbus::connection::Builder::address(h.session_address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let c = AtspiClient::new(s);
        let w = WindowInfo {
            window_id: 1,
            pid: f.pid,
            app_id: APP_ID.into(),
            title: TITLE.into(),
        };
        let snap = c.actions(&w).await.unwrap();
        eprintln!("gtk3: {:?} skipped={}", snap.walk, snap.skipped);
        assert!(snap.actions.is_empty());
        assert!(snap.nodes.is_empty(), "no GAction nodes");
        assert!(c.activate(&w, "click").await.is_err());
    });
    drop(rt);
    assert_eq!(f.count("clicked"), 0);
    h.shutdown().unwrap();
}

/// A test that panics with the harness up still leaves nothing behind:
/// Drop tears down during unwinding.
#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn drop_cleans_up_after_a_panic() {
    if !enabled() {
        return;
    }
    let seen = std::sync::Mutex::new(None);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(mut h) = Harness::start(Display::Shell) else {
            return;
        };
        h.spawn_fixture("gtk4");
        *seen.lock().unwrap() = Some((h.dir.clone(), h.marker(), h.pids()));
        panic!("deliberate failure with the harness up");
    }));
    let Some((dir, marker, pids)) = seen.into_inner().unwrap() else {
        return;
    };
    assert!(result.is_err());
    assert!(pids.len() >= 5);
    assert!(!dir.exists(), "{} left behind", dir.display());
    assert!(
        procs::marked(&marker).is_empty(),
        "marked processes survived"
    );
    for p in pids {
        assert!(!procs::environ(p).contains(&marker), "pid {p} survived");
    }
}

/// A1-8: a step of the harness start that panics after `$S` exists leaves
/// nothing behind (no process is started; runs in plain `cargo test`).
#[test]
fn a_panic_while_making_the_scratch_dir_leaves_nothing() {
    let base = std::env::var("SNAKE_HARNESS_TMP").unwrap_or_else(|_| "/tmp".into());
    let parent = tempfile::Builder::new()
        .prefix("efny-t")
        .tempdir_in(&base)
        .unwrap();
    for sub in ["home", "cfg", "run", "svc"] {
        let r = std::panic::catch_unwind(|| make_scratch(parent.path(), Some(sub)));
        assert!(r.is_err(), "blocking {sub} makes the start fail");
        let left: Vec<_> = std::fs::read_dir(parent.path())
            .unwrap()
            .flatten()
            .collect();
        assert!(left.is_empty(), "blocking {sub} left {left:?}");
    }
    // The good path hands the dir over intact.
    let s = make_scratch(parent.path(), None).keep();
    assert!(s.join("run").is_dir());
    std::fs::remove_dir_all(&s).unwrap();
}

/// A1-9: the isolation check runs at every teardown: a process of the
/// harness that carries a desktop-looking bus variable makes `shutdown`
/// fail. Only `sleep` and dbus-daemons run (plain `cargo test`).
#[test]
fn shutdown_runs_the_isolation_check() {
    let Some(mut h) = Harness::start_with(Display::None, false) else {
        return;
    };
    let clean = Harness::start_with(Display::None, false).unwrap();
    assert_eq!(clean.shutdown(), Ok(()));
    h.spawn_daemon(
        "leaky",
        &["/usr/bin/sleep", "30"],
        &[("AT_SPI_BUS_ADDRESS", "unix:path=/nonexistent/at-spi")],
    );
    let err = h.shutdown().unwrap_err();
    assert!(
        err.contains("ISOLATION") && err.contains("AT_SPI_BUS_ADDRESS"),
        "{err}"
    );
}
