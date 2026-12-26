//! Timings of the AT-SPI client from Rust, to compare with P0.6 (which
//! measured the same calls from Python). Prints a table; asserts only that
//! the calls work. Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test
//! atspi_timing -- --ignored --nocapture`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use std::time::{Duration, Instant};

use atspi::{AtspiClient, Tree, WindowInfo, ZbusTree};
use atspi_support::{a11y, enabled, Display, Harness, APP_ID, TITLE};

const N: usize = 200;

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn row(label: &str, mut v: Vec<Duration>) {
    v.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let p = |q: f64| ms(v[((v.len() as f64 - 1.0) * q).round() as usize]);
    let mean = v.iter().map(|d| ms(*d)).sum::<f64>() / v.len() as f64;
    eprintln!(
        "{label:<44} n={:<4} p50={:>6.2} p95={:>6.2} max={:>6.2} mean={:>6.2} ms",
        v.len(),
        p(0.5),
        p(0.95),
        ms(*v.last().unwrap()),
        mean
    );
}

async fn session(h: &Harness) -> zbus::Connection {
    zbus::connection::Builder::address(h.session_address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap()
}

/// Cold path, menu-open reads, frame-only GetActions, activate by name and
/// DoAction alone, for the app `w` (already on the registry).
async fn measure(h: &Harness, w: &WindowInfo, action: &str) {
    let c = AtspiClient::new(session(h).await);
    let t0 = Instant::now();
    let first = c.actions(w).await.unwrap();
    let cold = t0.elapsed();
    let walk = first.walk.clone().unwrap();
    eprintln!(
        "cold (connect + GetAddress + map + walk): {:.2} ms; walk {:.2} ms, {} nodes visited, {} kept, {} actions{}",
        cold.as_secs_f64() * 1000.0,
        walk.elapsed.as_secs_f64() * 1000.0,
        walk.visited,
        walk.action_nodes,
        first.actions.len(),
        if walk.truncated { " (TRUNCATED)" } else { "" }
    );
    let mut reads = Vec::new();
    for _ in 0..N {
        let s = c.actions(w).await.unwrap();
        assert!(s.walk.is_none());
        reads.push(s.read.elapsed);
    }
    row(
        &format!("menu-open read ({} nodes)", first.nodes.len()),
        reads,
    );

    let frame = c.frame(w).await.unwrap();
    let tree = ZbusTree::new(session(h).await);
    let n_frame = tree.actions(&frame).await.unwrap().len();
    let mut frame_reads = Vec::new();
    for _ in 0..N {
        let t = Instant::now();
        tree.actions(&frame).await.unwrap();
        frame_reads.push(t.elapsed());
    }
    row(
        &format!("(a) frame GetActions ({n_frame} entries)"),
        frame_reads,
    );

    let mut acts = Vec::new();
    for _ in 0..N {
        acts.push(c.activate(w, action).await.unwrap().elapsed);
    }
    row(
        &format!("(b') activate {action} (re-read + DoAction)"),
        acts,
    );

    let owner = &first.nodes[first.actions[action].node].node;
    let mut dos = Vec::new();
    for _ in 0..N {
        let list = tree.actions(owner).await.unwrap();
        let i = list.iter().position(|n| n == action).unwrap() as i32;
        let t = Instant::now();
        assert!(tree.do_action(owner, i).await.unwrap());
        dos.push(t.elapsed());
    }
    row(&format!("(b) DoAction({action}) alone"), dos);
}

#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn timing_fixture() {
    if !enabled() {
        return;
    }
    let Some(mut h) = Harness::start(Display::Shell) else {
        return;
    };
    let f = h.spawn_fixture("gtk4");
    eprintln!("== GTK4 fixture (frame after {:?})", f.ready_after);
    let w = WindowInfo {
        window_id: 1,
        pid: f.pid,
        app_id: APP_ID.into(),
        title: TITLE.into(),
    };
    rt().block_on(measure(&h, &w, "win.ping"));
    assert!(f.wait_line("win.ping", 2 * N));
    h.shutdown().unwrap();
}

/// The app P0.6 timed. An even number of toggles leaves the (in-memory)
/// setting as it was.
#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn timing_text_editor() {
    if !enabled() {
        return;
    }
    let app = "/usr/bin/gnome-text-editor";
    if !std::path::Path::new(app).exists() {
        eprintln!("skipped: {app} is not installed");
        return;
    }
    let Some(mut h) = Harness::start(Display::Shell) else {
        return;
    };
    let pid = h.spawn_app(&[app], &[]);
    let ((bus, path), took) = h.wait_frame(pid);
    // The extension passes the window title; a frame whose Name differs is
    // not cached (A1-3), and the menu-open timings below need the cache.
    let title = a11y::name(&a11y::connect(&h.a11y_address).unwrap(), &bus, &path).unwrap();
    eprintln!("== GNOME Text Editor {title:?} (frame after {took:?})");
    let w = WindowInfo {
        window_id: 1,
        pid,
        app_id: "org.gnome.TextEditor".into(),
        title,
    };
    rt().block_on(measure(&h, &w, "settings.show-line-numbers"));
    h.shutdown().unwrap();
}
