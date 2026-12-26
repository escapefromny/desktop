//! The AT-SPI client against the GTK4 fixture under a headless gnome-shell,
//! on private session, system and a11y buses (tests/atspi_support).
//! Opt-in: `SNAKE_HEADLESS_TESTS=1 cargo test --test atspi_headless -- --ignored`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use atspi::{AtspiClient, AtspiError, WindowInfo};
use atspi_support::{a11y, enabled, Display, Fixture, Harness, APP_ID, TITLE};

const GATE: &str = "SNAKE_HEADLESS_TESTS=1 starts a headless gnome-shell";

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// A harness with one GTK4 fixture, or None when not opted in / no GNOME.
fn setup() -> Option<(Harness, Fixture)> {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return None;
    }
    let mut h = Harness::start(Display::Shell)?;
    let f = h.spawn_fixture("gtk4");
    Some((h, f))
}

async fn client(h: &Harness) -> AtspiClient {
    let session = zbus::connection::Builder::address(h.session_address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    AtspiClient::new(session)
}

fn win(pid: u32) -> WindowInfo {
    WindowInfo {
        window_id: 1,
        pid,
        app_id: APP_ID.into(),
        title: TITLE.into(),
    }
}

#[test]
#[ignore = "headless gnome-shell; see GATE"]
fn reads_frame_and_descendant_actions_without_switching_a11y_on() {
    let Some((h, f)) = setup() else { return };
    let session = h.session();
    assert!(
        !a11y::status(&session, "IsEnabled").unwrap(),
        "{GATE}: a11y off before"
    );
    rt().block_on(async {
        let c = client(&h).await;
        let snap = c.actions(&win(f.pid)).await.unwrap();
        let walk = snap.walk.clone().expect("first read walks");
        eprintln!(
            "walk {walk:?}; nodes {}; actions {:?}",
            snap.nodes.len(),
            snap.actions.keys()
        );
        // Window actions are on the frame.
        for name in ["win.ping", "win.flag", "win.toggle-gate"] {
            let loc = &snap.actions[name];
            assert_eq!(snap.nodes[loc.node].depth, 0, "{name} on the frame");
        }
        // The widget-class action lives on the child widget only.
        let poke = &snap.actions["panel.poke"];
        assert!(
            snap.nodes[poke.node].depth >= 1,
            "panel.poke found by the walk"
        );
        // Disabled and parameterized actions are absent (presence = enabled).
        assert!(!snap.has("win.gated"));
        assert!(!snap.has("win.with-param"));
        // A second read is the menu-open path: no walk, cached nodes only.
        let again = c.actions(&win(f.pid)).await.unwrap();
        assert!(again.walk.is_none());
        assert_eq!(again.read.nodes_read, snap.nodes.len());
        assert_eq!(
            again.actions.keys().collect::<Vec<_>>(),
            snap.actions.keys().collect::<Vec<_>>()
        );
    });
    assert!(
        !a11y::status(&session, "IsEnabled").unwrap(),
        "a11y still off after"
    );
    assert!(!a11y::status(&session, "ScreenReaderEnabled").unwrap());
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless gnome-shell; see GATE"]
fn presence_follows_enabled_and_the_read_is_live() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        assert!(!c.actions(&w).await.unwrap().has("win.gated"));
        assert_eq!(
            c.activate(&w, "win.gated").await.unwrap_err(),
            AtspiError::ActionAbsent("win.gated".into())
        );

        c.activate(&w, "win.toggle-gate").await.unwrap();
        assert!(f.wait_line("gate on", 1));
        let on = c.actions(&w).await.unwrap();
        assert!(on.walk.is_none(), "seen by the cheap re-read, no new walk");
        assert!(on.has("win.gated"));
        c.activate(&w, "win.gated").await.unwrap();
        assert!(f.wait_line("win.gated", 1));

        c.activate(&w, "win.toggle-gate").await.unwrap();
        assert!(f.wait_line("gate off", 1));
        assert!(!c.actions(&w).await.unwrap().has("win.gated"));
        assert_eq!(
            c.activate(&w, "win.gated").await.unwrap_err(),
            AtspiError::ActionAbsent("win.gated".into())
        );
    });
    assert_eq!(f.count("win.gated"), 1, "the disabled action never ran");
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless gnome-shell; see GATE"]
fn activates_a_stateful_toggle_and_a_descendant_action() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        // Activation before any read maps and walks by itself.
        let done = c.activate(&w, "win.flag").await.unwrap();
        eprintln!("win.flag: {done:?}");
        assert!(f.wait_line("flag=True", 1));
        c.activate(&w, "win.flag").await.unwrap();
        assert!(f.wait_line("flag=False", 1));
        let poke = c.activate(&w, "panel.poke").await.unwrap();
        assert!(f.wait_line("panel.poke", 1));
        assert_ne!(
            poke.node,
            c.frame(&w).await.unwrap(),
            "ran on the child, not the frame"
        );
        for absent in ["win.with-param", "app.nothing", "click"] {
            assert_eq!(
                c.activate(&w, absent).await.unwrap_err(),
                AtspiError::ActionAbsent(absent.into())
            );
        }
    });
    let lines = f.ran();
    assert_eq!(
        lines,
        ["ready", "flag=True", "flag=False", "panel.poke"],
        "nothing else ran"
    );
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless gnome-shell; see GATE"]
fn activation_uses_the_index_the_name_has_now() {
    let Some((h, f)) = setup() else { return };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        let before = c.actions(&w).await.unwrap();
        let frame_list = |s: &atspi::ActionSnapshot| {
            let mut v: Vec<_> = s
                .actions
                .iter()
                .filter(|(_, l)| l.node == 0)
                .map(|(n, l)| (l.index, n.clone()))
                .collect();
            v.sort();
            v
        };
        eprintln!("before: {:?}", frame_list(&before));
        c.activate(&w, "win.toggle-gate").await.unwrap();
        let after = c.actions(&w).await.unwrap();
        eprintln!("after:  {:?}", frame_list(&after));
        let shifted: Vec<_> = before
            .actions
            .iter()
            .filter(|(n, l)| l.node == 0 && after.actions[*n].index != l.index)
            .map(|(n, _)| n.clone())
            .collect();
        assert!(
            !shifted.is_empty(),
            "enabling win.gated shifts the frame list"
        );
        // Activate a shifted action by name with only the stale snapshot
        // in hand: the client must run it, not whatever is at its old index.
        let name = if shifted.contains(&"win.toggle-gate".to_string()) {
            "win.toggle-gate"
        } else {
            "win.flag"
        };
        assert!(
            shifted.contains(&name.to_string()),
            "expected {name} among {shifted:?}"
        );
        let stale = before.actions[name].index;
        let done = c.activate(&w, name).await.unwrap();
        assert_ne!(done.index, stale);
        assert_eq!(done.index, after.actions[name].index);
    });
    let lines = f.lines();
    assert!(
        !lines.iter().any(|l| l == "win.gated"),
        "the wrong action ran: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l == "gate off" || l == "flag=True"),
        "{lines:?}"
    );
    h.shutdown().unwrap();
}

#[test]
#[ignore = "headless gnome-shell; see GATE"]
fn a_closed_app_is_an_error_and_its_successor_is_found() {
    let Some((mut h, f)) = setup() else { return };
    let rt = rt();
    let c = rt.block_on(client(&h));
    let w = win(f.pid);
    rt.block_on(async { c.actions(&w).await.unwrap() });
    h.stop_app(f.pid);
    let err = rt.block_on(c.actions(&w)).unwrap_err();
    eprintln!("after the app exited: {err}");
    assert!(
        matches!(err, AtspiError::NoApp { .. } | AtspiError::NoFrame),
        "{err:?}"
    );
    assert_eq!(rt.block_on(c.activate(&w, "win.ping")).unwrap_err(), err);
    let g = h.spawn_fixture("gtk4");
    let w2 = win(g.pid);
    rt.block_on(async {
        assert!(c.actions(&w2).await.unwrap().has("win.ping"));
        c.activate(&w2, "win.ping").await.unwrap();
    });
    assert!(g.wait_line("win.ping", 1));
    assert_eq!(f.count("win.ping"), 0);
    drop(c);
    drop(rt);
    h.shutdown().unwrap();
}
