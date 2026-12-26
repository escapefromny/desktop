//! G1 under A1's rules against a real GTK3 app (fixture_gtk3_menu.py) on
//! broadwayd, on private session, system and a11y buses: a stopped app
//! times out per call and answers again without a reconnect or a new read
//! (A1-5); a focus reads the menus again and keeps a learned popover
//! submenu (A1-6); another process never gets this window's menus (A1-2).
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test gtk3_headless_rules -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use std::time::{Duration, Instant};

use atspi::gtk3::{flatten, Gtk3Error, Gtk3Item, Gtk3Menu, Gtk3MenuClient, ItemKind};
use atspi::{AtspiError, WindowInfo};
use atspi_support::{a11y, enabled, procs, Display, Fixture, Harness, APP_ID, TITLE};

fn setup() -> Option<(Harness, Fixture)> {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return None;
    }
    let mut h = Harness::start(Display::Broadway)?;
    let f = h.spawn_fixture("gtk3_menu");
    Some((h, f))
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

async fn client(h: &Harness) -> Gtk3MenuClient {
    let session = zbus::connection::Builder::address(h.session_address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    Gtk3MenuClient::new(session)
}

fn win(pid: u32) -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid,
        app_id: APP_ID.into(),
        title: TITLE.into(),
    }
}

fn item<'a>(menus: &'a [Gtk3Menu], label: &str) -> &'a Gtk3Item {
    menus
        .iter()
        .flat_map(|m| flatten(&m.items))
        .find(|i| i.label == label)
        .unwrap_or_else(|| panic!("no item {label:?}"))
}

/// SIGSTOPs a process and SIGCONTs it when dropped, also on a panic.
struct Stopped(i32);

impl Stopped {
    fn new(pid: u32) -> Self {
        procs::kill(pid as i32, libc::SIGSTOP);
        Stopped(pid as i32)
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        procs::kill(self.0, libc::SIGCONT);
    }
}

fn finish(h: Harness, f: &Fixture) {
    let shown: Vec<_> = f
        .lines()
        .into_iter()
        .filter(|l| l.starts_with("shown"))
        .collect();
    assert!(shown.is_empty(), "a popover or menu was shown: {shown:?}");
    assert!(!a11y::status(&h.session(), "IsEnabled").unwrap());
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn a_stopped_app_times_out_per_call_and_answers_again() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let snap = c.menus(&w).await.unwrap();
        let poke = item(&snap.menus, "Poke").id();
        {
            let _stopped = Stopped::new(f.pid);
            for what in ["menus", "click"] {
                let started = Instant::now();
                let err = match what {
                    "menus" => c.menus(&w).await.map(|_| ()).unwrap_err(),
                    _ => c.click(&w, &poke).await.map(|_| ()).unwrap_err(),
                };
                let took = started.elapsed();
                eprintln!("{what} on a stopped app: {err} after {took:?}");
                assert!(
                    matches!(err, Gtk3Error::Atspi(AtspiError::Timeout(_))),
                    "{what}: {err:?}"
                );
                assert!(
                    took >= Duration::from_millis(240) && took < Duration::from_millis(1500),
                    "{what}: {took:?}"
                );
            }
        }
        // Answers again: the entry and the connection were kept.
        let again = c.menus(&w).await.unwrap();
        assert!(again.read.is_none(), "no new read");
        assert_eq!(again.menus, snap.menus);
        // The click that timed out before its DoAction never ran.
        async_io::Timer::after(Duration::from_millis(300)).await;
        assert_eq!(f.count("poke"), 0, "{:?}", f.lines());
        c.click(&w, &poke).await.unwrap();
        assert!(f.wait_line("poke", 1), "{:?}", f.lines());
    });
    finish(h, &f);
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn focus_in_reads_again_and_keeps_a_learned_submenu() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let snap = c.focus_in(&w).await.unwrap();
        assert!(snap.read.is_some());
        let done = c.click(&w, &item(&snap.menus, "Zoom").id()).await.unwrap();
        assert!(done.opened_submenu);
        let again = c.focus_in(&w).await.unwrap();
        let stats = again.read.as_ref().expect("read again");
        assert_eq!(
            stats.popovers_navigated, 0,
            "the popover is on its main page"
        );
        let ItemKind::Submenu(kids) = &item(&again.menus, "Zoom").kind else {
            panic!("the learned submenu was not carried over")
        };
        let labels: Vec<_> = kids.iter().map(|k| k.label.as_str()).collect();
        assert_eq!(labels, ["Zoom In", "Zoom Out"]);
        c.click(&w, &kids[1].id()).await.unwrap();
        assert!(f.wait_line("zoom-out", 1), "{:?}", f.lines());
    });
    finish(h, &f);
}

#[test]
#[ignore = "headless broadwayd; SNAKE_HEADLESS_TESTS=1"]
fn another_process_never_gets_this_windows_menus() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        // Same app id and title, the pid of a process with no AT-SPI app
        // (this test runner).
        let other = win(std::process::id());
        let err = c.menus(&other).await.unwrap_err();
        assert!(
            matches!(err, Gtk3Error::Atspi(AtspiError::NoApp { .. })),
            "{err:?}"
        );
        let snap = c.menus(&win(f.pid)).await.unwrap();
        let poke = item(&snap.menus, "Poke").id();
        let err = c.click(&other, &poke).await.unwrap_err();
        assert!(matches!(err, Gtk3Error::Atspi(AtspiError::NoApp { .. })));
        assert_eq!(f.count("poke"), 0);
    });
    finish(h, &f);
}
