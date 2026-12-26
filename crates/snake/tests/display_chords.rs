//! C1: the menus show the chord cabbie maps to each accelerator
//! (`accel_display`, Mac glyphs), with `accel` unchanged. No cabbie means
//! raw accelerators; a slow cabbie never holds up FocusChanged, and holds
//! up OpenSubmenu at most 100 ms, after which a late answer for the same
//! focus raises MenusChanged once. snake never starts cabbie.

mod bus_support;
mod fake_app;
mod fake_cabbie;

use std::time::{Duration, Instant};

use bus_support::*;
use fake_app::busy::{timed, BOUND};
use fake_app::client::*;
use fake_cabbie::setup::*;
use fake_cabbie::*;

#[test]
fn with_no_cabbie_the_accelerators_are_raw() {
    let s = setup("chords-none");
    s.focus();
    raw(&s.open_tools());
    raw(&s.open_tools());
}

#[test]
fn cabbie_s_chords_are_shown_with_glyphs_and_accel_is_unchanged() {
    let s = with_cabbie("chords-answer");
    s.focus();
    let items = open_until(&s, |i| shown(i, "Frob").1.is_some());
    assert_eq!(
        shown(&items, "Frob"),
        ("<Primary>j".into(), Some("⌘J".into()))
    );
    assert_eq!(
        shown(&items, "Undo Frob"),
        ("<Primary><Shift>j".into(), Some("⇧⌘J".into()))
    );
    assert_eq!(entry(&items, "Plain").get("accel_display"), None);
    // Asked for this app, the accelerators in GTK syntax, and once: the
    // next open is served from the cache.
    s.open_tools();
    let calls = s.cabbie().calls();
    let asked: Vec<&String> = calls.iter().flat_map(|(_, _, a)| a).collect();
    assert!(
        asked.contains(&&"<Primary>j".to_string())
            && asked.contains(&&"<Primary><Shift>j".to_string()),
        "{calls:?}"
    );
    assert_eq!(
        asked.iter().filter(|a| a.as_str() == "<Primary>j").count(),
        1,
        "{calls:?}"
    );
    assert!(
        calls
            .iter()
            .all(|(id, class, _)| id == "org.example.Chords" && class == "org.example.Chords"),
        "{calls:?}"
    );
}

#[test]
fn focus_changed_prefetches_the_frame_s_accelerators() {
    let s = with_cabbie("chords-prefetch");
    s.focus();
    let deadline = Instant::now() + Duration::from_secs(5);
    while s.cabbie().calls().is_empty() {
        assert!(Instant::now() < deadline, "no lookup after FocusChanged");
        std::thread::sleep(Duration::from_millis(10));
    }
    let (_, _, asked) = &s.cabbie().calls()[0];
    assert!(asked.contains(&"<Primary>j".to_string()), "{asked:?}");
    // The open is served from what the focus looked up.
    std::thread::sleep(Duration::from_millis(200));
    let items = s.open_tools();
    assert_eq!(shown(&items, "Frob").1.as_deref(), Some("⌘J"));
    assert_eq!(s.cabbie().calls().len(), 1, "the open asked again");
}

#[test]
fn a_dbusmenu_app_s_accelerators_are_asked_in_gtk_syntax() {
    let bus = Bus::new("chords-dm");
    let cabbie = FakeCabbie::new(&bus.address, &[("<Control>s", "Cmd-S")], Some(1));
    let _snake = bus.snake();
    bus.wait_owned(SNAKE);
    let tree = fake_app::node(
        0,
        "",
        &[],
        vec![fake_app::node(
            1,
            "_File",
            &[],
            vec![fake_app::node(10, "_Save", &["Control", "s"], vec![])],
        )],
    );
    let app = fake_app::DbusmenuApp::new(&bus.address, tree);
    app.register(5);
    let c = Client {
        conn: bus.connect(),
    };
    c.focus(&Window {
        app_id: "org.example.Dm",
        window_id: 5,
        ..Window::default()
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let items = loop {
        let items = c.open("k:file");
        if entry(&items, "Save").get("accel_display").is_some() {
            break items;
        }
        assert!(
            Instant::now() < deadline,
            "no chord for Save: {items:?} {:?}",
            cabbie.calls()
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(entry(&items, "Save")["accel"], "Ctrl+s");
    assert_eq!(entry(&items, "Save")["accel_display"], "⌘S");
}

/// A cabbie whose DisplayChords takes `ms`.
fn slow(tag: &str, ms: u64) -> Setup {
    let s = with_cabbie(tag);
    s.cabbie().set(|c| c.delay_ms = ms);
    s
}

#[test]
fn a_slow_cabbie_does_not_hold_up_focus_changed() {
    let s = slow("chords-slow-focus", 3000);
    for _ in 0..3 {
        let took = s.focus();
        assert!(took < BOUND, "FocusChanged took {took:?}");
    }
}

#[test]
fn a_slow_cabbie_answers_raw_then_raises_menus_changed_once() {
    let s = slow("chords-slow-open", 600);
    s.focus();
    let (items, took) = timed(|| s.open_tools());
    assert!(
        took >= Duration::from_millis(90),
        "did not wait for the lookup: {took:?}"
    );
    raw(&items);
    s.changed
        .recv_timeout(Duration::from_millis(600) + SETTLE)
        .expect("no MenusChanged after cabbie answered");
    assert_eq!(count(&s.changed, SETTLE), 0, "more than one MenusChanged");
    // The refetch, and the open after it, have the chords.
    s.focus();
    let items = s.open_tools();
    assert_eq!(shown(&items, "Frob").1.as_deref(), Some("⌘J"));
    assert_eq!(count(&s.changed, SETTLE), 0);
}

#[test]
fn several_opens_while_cabbie_is_slow_raise_one_menus_changed() {
    let s = slow("chords-slow-many", 700);
    s.focus();
    for menu in [TOOLS, "k:file", TOOLS] {
        let (_, took) = timed(|| s.c.open(menu));
        assert!(took < OPEN_BOUND, "{menu} took {took:?}");
    }
    s.changed
        .recv_timeout(Duration::from_millis(1400) + SETTLE)
        .expect("no MenusChanged");
    assert_eq!(
        count(&s.changed, SETTLE),
        0,
        "more than one MenusChanged for one focus"
    );
}

#[test]
fn no_menus_changed_when_focus_moved_before_cabbie_answered() {
    let s = slow("chords-slow-moved", 600);
    s.focus();
    raw(&s.open_tools());
    s.c.focus(&Window {
        app_id: "org.example.Other",
        ..Window::default()
    });
    assert_eq!(
        count(&s.changed, Duration::from_millis(1200) + SETTLE),
        0,
        "MenusChanged for a focus that moved on"
    );
}

#[test]
fn snake_never_starts_cabbie() {
    let marker = "activated";
    let bus = Bus::with_services("chords-noauto", &[(CABBIE, "/bin/sh ACTIVATE")]);
    // The service's command: write a marker in the bus's dir.
    let script = bus.path("activate.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ntouch '{}'\nexit 1\n",
            bus.path(marker).display()
        ),
    )
    .unwrap();
    let svc = bus.path(&format!("services/{CABBIE}.service"));
    let text = std::fs::read_to_string(&svc)
        .unwrap()
        .replace("ACTIVATE", &script.display().to_string());
    std::fs::write(&svc, text).unwrap();
    let c = Client {
        conn: bus.connect(),
    };
    c.conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ReloadConfig",
            &(),
        )
        .unwrap();
    let s = setup_with(bus, |_| None);
    s.focus();
    for _ in 0..3 {
        raw(&s.open_tools());
    }
    std::thread::sleep(Duration::from_millis(500));
    assert!(!s.bus.path(marker).exists(), "snake started cabbie");
    // The service file works: a call that allows auto-start starts it.
    let _ =
        s.c.conn
            .call_method(Some(CABBIE), CABBIE_PATH, Some(CABBIE_IFACE), "Status", &());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !s.bus.path(marker).exists() {
        assert!(
            Instant::now() < deadline,
            "the service file never started anything"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
