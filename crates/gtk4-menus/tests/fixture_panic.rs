//! Nested-shell integration test of the panic knob (review RA-5): for
//! every guard in the crate's list (`GUARDS` in src/guard.rs, read from the
//! source), `EFNY_GTK4_MENUS_PANIC=<guard>` plus what makes that guard run
//! is caught and logged, and the app keeps running. Only harmless fixture
//! actions are activated (rule R1).
//!
//! Ignored by default (nested headless gnome-shell, gjs, python3-gi,
//! dbus-daemon, gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test fixture_panic -- --ignored --test-threads=1

mod support;

use std::collections::BTreeSet;

use support::fixture::{self, app_action, win_action};
use support::{App, Session};

/// What makes a guard run once the fixture is READY.
#[derive(Clone, Copy)]
enum Trigger {
    /// It runs during the launch.
    Launch,
    /// App actions of the fixture, in order (each waited for).
    App(&'static [&'static str]),
    /// Activating a window action (a proxy).
    Win(&'static str),
    /// `SetState` of a window action to `<true>`.
    SetState(&'static str),
}
use Trigger::*;

/// (guard, extra environment, trigger, whether Mutter still has the
/// menubar path). `existing-windows` runs only when GIO loads the module
/// off the main thread: the PyGObject app below.
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    Trigger,
    bool,
);
const CASES: &[Case] = &[
    ("g-io-module-load", &[], Launch, false),
    ("g-io-module-unload", &[], Launch, true),
    ("late-startup", &[], Launch, false),
    ("window-added", &[], Launch, false),
    // GTK notifies active-window on a focus change or when the active
    // window goes, not when the first window is added.
    (
        "active-window",
        &[],
        App(&["test-second-window", "test-close-second"]),
        true,
    ),
    ("map", &[], Launch, true),
    ("idle-refresh", &[], Launch, true),
    ("menubar-notify", &[], App(&["test-own-menubar"]), true),
    (
        "show-menubar-notify",
        &[("FIXTURE_SHOW_MENUBAR", "late")],
        Launch,
        true,
    ),
    ("items-changed", &[], App(&["test-mutate"]), true),
    ("menu-model-notify", &[], App(&["test-popup-lazy"]), true),
    ("popover-map", &[], App(&["test-popup"]), true),
    (
        "visible-child-notify",
        &[],
        App(&["test-switch-page"]),
        true,
    ),
    ("proxy-activate", &[], Win("efny.fixture.hello"), true),
    (
        "proxy-change-state",
        &[],
        SetState("efny.search-options.case-sensitive"),
        true,
    ),
    (
        "mirror-notify",
        &[],
        Win("efny.search-options.case-sensitive"),
        true,
    ),
    ("property-notify", &[], Win("efny.fixture.compact"), true),
    // test-mutate makes the Wrap proxy stateful: the stateless one is
    // removed and finalized, which frees its target.
    ("free-target", &[], App(&["test-mutate"]), true),
];

/// The names in `GUARDS` in src/guard.rs.
fn crate_guards() -> BTreeSet<String> {
    let src = support::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/guard.rs"));
    let list = src
        .split_once("const GUARDS: &[&str] = &[")
        .and_then(|(_, r)| r.split_once("];"))
        .expect("GUARDS in src/guard.rs")
        .0;
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn caught(app: &App, guard: &str) {
    assert!(
        app.wait_module(
            &format!("PANIC caught in {guard}: EFNY_GTK4_MENUS_PANIC={guard}"),
            5
        ),
        "{guard}: {}",
        app.module()
    );
}

#[test]
fn every_guard_has_a_case() {
    let mut covered: BTreeSet<String> = CASES.iter().map(|c| c.0.to_string()).collect();
    covered.insert("existing-windows".into());
    let guards = crate_guards();
    assert_eq!(guards.len(), 19, "{guards:?}");
    assert_eq!(covered, guards);
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn the_panic_knob_in_any_guard_leaves_the_app_running() {
    let s = Session::up("panic");
    for &(guard, extra, trigger, exported) in CASES {
        let mut env = vec![("EFNY_GTK4_MENUS_PANIC", guard)];
        env.extend_from_slice(extra);
        let app = fixture::launch(&s, guard, &env, true);
        match trigger {
            Launch => {}
            App(actions) => {
                for action in actions {
                    app_action(&s, action);
                    let done = match *action {
                        "test-second-window" => "SECOND READY",
                        "test-close-second" => "SECOND CLOSED",
                        _ => "",
                    };
                    assert!(app.wait_output(done, 20), "{guard}: {}", app.output());
                }
            }
            Win(action) => {
                win_action(&s, action, "[]").unwrap();
            }
            SetState(action) => {
                s.call(
                    fixture::ID,
                    fixture::WIN,
                    "org.gtk.Actions.SetState",
                    &[action, "<true>", "{}"],
                )
                .unwrap();
            }
        }
        caught(&app, guard);
        // Still running, its main loop answering.
        app_action(&s, "about");
        assert!(
            app.wait_output("FIXTURE ACTIVATED app.about", 5),
            "{guard}: {}",
            app.output()
        );
        assert!(app.alive(), "{guard}");
        // The main window, not a popup (test-popup*) the probe also lists.
        let main = |w: &support::Win| {
            (w.pid == app.pid || support::parent_of(w.pid) == Some(app.pid))
                && w.app_id == fixture::ID
        };
        let win = support::wait_for(20, || s.windows().into_iter().find(main))
            .unwrap_or_else(|| panic!("{guard}: no main window: {:?}", s.windows()));
        assert_eq!(win.menubar.is_empty(), !exported, "{guard}: {win:?}");
        let out = app.output();
        match guard {
            "proxy-activate" => assert!(
                !out.contains("ACTIVATED fixture.hello"),
                "the panicking guard ran its body"
            ),
            "proxy-change-state" => assert!(
                !out.contains("STATE case-sensitive true"),
                "the panicking guard ran its body"
            ),
            _ => {}
        }
        app.close();
    }

    // Loaded from a worker thread: the existing windows are looked at from
    // the main loop, in the `existing-windows` guard.
    let py = support::support_dir().join("late_thread.py");
    let dir = s.module_dir.to_str().unwrap().to_string();
    let app = s.launch(
        "existing-windows",
        &["python3", "-I", py.to_str().unwrap()],
        &[
            ("LATE_LOAD", &dir),
            ("G_DEBUG", "fatal-criticals"),
            ("EFNY_GTK4_MENUS_PANIC", "existing-windows"),
        ],
        false,
    );
    assert!(app.wait_output("READY", 30), "{}", app.output());
    caught(&app, "existing-windows");
    assert!(app.alive());
    app.close();
}
