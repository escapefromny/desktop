//! Nested-shell integration tests of a menu button whose model lives on its
//! popover (G1), with a Yelp-shaped libadwaita fixture
//! (support/yelp_fixture.js): Help's primary menu button has no
//! menu-model, only a GtkPopoverMenu as its popover. That popover's model
//! is the source, under every rule of F1 (primary first, header bars and
//! toolbars only, untitled mark, no invented label); a popover that is not
//! a GtkPopoverMenu (Bookmarks) contributes nothing; a replaced popover or
//! a new model on the popover refills.
//!
//! Ignored by default (nested headless gnome-shell, gjs with libadwaita
//! 1, dbus-daemon, gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test yelp_shaped -- --ignored --test-threads=1

mod support;

use support::fixture::{Top, mark, menus, top_dicts, top_items};
use support::yelp::{self, act, launch};
use support::{App, Session, wait_for};

/// The primary menu's actions (the zoom controls are a custom item: not
/// copied).
const PRIMARY: [&str; 7] = [
    "win.yelp-window-new",
    "win.yelp-window-find",
    "win.yelp-view-print",
    "win.yelp-view-go-previous",
    "win.yelp-view-go-next",
    "win.yelp-window-go-all",
    "win.yelp-show-about-dialog",
];

/// What only the Bookmarks popover (custom widgets) and the primary
/// popover's custom child show.
const NEVER: [&str; 7] = [
    "Bookmarks",
    "Bookmark Row",
    "Add Bookmark",
    "yelp-bookmark-add",
    "yelp-bookmark-remove",
    "zoom-controls",
    "yelp-application-",
];

fn want(label: &str, role: Option<&str>) -> Top {
    Top {
        label: label.into(),
        source: Some(mark()),
        role: role.map(Into::into),
    }
}

fn all(s: &Session) -> String {
    menus(s, yelp::ID, yelp::MENUBAR)
}

fn nothing_of_the_custom_popovers(s: &Session) {
    let all = all(s);
    for x in NEVER {
        assert!(!all.contains(x), "{x} exported: {all}");
    }
}

/// Waits until the export does (`want`) or does not contain `needle`.
fn wait_export(s: &Session, app: &App, needle: &str, want: bool) {
    assert!(
        wait_for(5, || (all(s).contains(needle) == want).then_some(())).is_some(),
        "{needle:?} {} the export: {}\nmodule:\n{}",
        if want { "never in" } else { "still in" },
        all(s),
        app.module()
    );
}

/// (refreshes scheduled, refreshes run) in a module log: each schedule
/// is one idle run (they are coalesced), which logs `refresh: ...` (or
/// `refresh deferred`, for a background window).
fn refreshes_in(log: &str) -> (usize, usize) {
    // A line's message follows `pid=<pid> `.
    let messages = || {
        log.lines()
            .filter_map(|l| l.split_once(" pid=")?.1.split_once(' ').map(|(_, m)| m))
    };
    let n = |p: &[&str]| {
        messages()
            .filter(|m| p.iter().any(|p| m.starts_with(p)))
            .count()
    };
    (
        n(&["refresh scheduled ("]),
        n(&["refresh: ", "refresh deferred"]),
    )
}

fn refreshes(app: &App) -> (usize, usize) {
    refreshes_in(&app.module())
}

#[test]
fn refresh_lines_count_by_message() {
    let log = "[gtk4-menus] t=0.1 pid=7 refresh scheduled (map)
[gtk4-menus] t=0.2 pid=7 refresh: 1 menus [Some(\"refresh: x\")] from 1 sources, 7 items
[gtk4-menus] t=0.3 pid=7 refresh scheduled (menu-model)
[gtk4-menus] t=0.4 pid=7 refresh: unchanged (0 menus)
[gtk4-menus] t=0.5 pid=7 refresh scheduled (active-window)
[gtk4-menus] t=0.6 pid=7 refresh deferred: not the active window
[gtk4-menus] t=0.7 pid=7 refresh scheduled (popover)
[gtk4-menus] t=0.8 pid=7   not exported: menu button Some(\"refresh: y\") (in a popover or dialog)
refresh: a line that is not the module's
";
    assert_eq!(refreshes_in(log), (4, 3));
    assert_eq!(refreshes_in(""), (0, 0));
}

/// Runs the app action `name` (as `act`) and waits until the refresh it
/// scheduled, and every one before it, has run.
fn act_and_settle(s: &Session, app: &App, name: &str, line: &str) {
    let (before, _) = refreshes(app);
    act(s, app, name, line);
    assert!(
        wait_for(5, || {
            let (scheduled, run) = refreshes(app);
            (scheduled > before && run == scheduled).then_some(())
        })
        .is_some(),
        "no refresh after app.{name}: {:?}\nmodule:\n{}",
        refreshes(app),
        app.module()
    );
}

fn healthy(app: &App) {
    assert!(app.alive());
    assert!(!app.output().contains("CRITICAL"), "{}", app.output());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn yelp_exports_the_primary_popover_menu_as_the_app_menu() {
    let s = Session::up("yelp");
    let app = launch(&s, "yelp", &[]);
    assert_eq!(s.window_of(app.pid).menubar, yelp::MENUBAR);
    // The primary menu alone, as the app menu (its tooltip "Menu" is not
    // used); nothing for Bookmarks.
    assert_eq!(
        top_items(&s, yelp::ID, yelp::MENUBAR),
        [want("Yelp Fixture", Some("app"))],
        "{}",
        app.module()
    );
    // Menus.Start lists the sections in no fixed order: presence only.
    let all = all(&s);
    for a in PRIMARY {
        assert!(all.contains(&format!("'action': <'{a}'>")), "{a}: {all}");
    }
    nothing_of_the_custom_popovers(&s);
    // A button without a model at all is not "left out": no log line.
    assert!(!app.module().contains("Bookmarks"), "{}", app.module());

    // The exported item reaches the app (a window action: no proxy).
    s.call(
        yelp::ID,
        yelp::WIN,
        "org.gtk.Actions.Activate",
        &["yelp-window-find", "[]", "{}"],
    )
    .unwrap();
    assert!(
        app.wait_output("YELP ACTIVATED win.yelp-window-find", 5),
        "{}",
        app.output()
    );

    // The Bookmarks popover maps and goes: not a source, so not watched;
    // the next refill (a change in the primary model) still has none of it.
    act(&s, &app, "test-popup-bookmarks", "POPUP bookmarks");
    act(&s, &app, "test-popdown-bookmarks", "POPDOWN bookmarks");
    act(&s, &app, "test-mutate", "MUTATED");
    wait_export(&s, &app, "win.yelp-mutated", true);
    assert!(
        !app.module().contains("refresh scheduled (popover map)"),
        "{}",
        app.module()
    );
    assert_eq!(top_dicts(&s, yelp::ID, yelp::MENUBAR).len(), 1);
    nothing_of_the_custom_popovers(&s);
    healthy(&app);
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn popover_menus_follow_every_selection_rule() {
    let s = Session::up("yelp-edges");
    let app = launch(&s, "yelp-edges", &[("YELP_EDGES", "1")]);
    // Primary first, then the header bar's start box in packing order: the
    // labelled one, the untitled one; the one whose popover menu has no
    // model gives nothing, the content one is not in a bar.
    let top = top_items(&s, yelp::ID, yelp::MENUBAR);
    assert_eq!(
        top,
        [
            want("Yelp Fixture", Some("app")),
            want("Popover Label", None),
            want("", Some("untitled")),
        ],
        "{}",
        app.module()
    );
    let dicts = top_dicts(&s, yelp::ID, yelp::MENUBAR);
    assert!(!dicts[2].contains("'label'"), "{}", dicts[2]);
    let all = all(&s);
    for a in ["app.edge-labelled", "app.edge-untitled"] {
        assert!(all.contains(&format!("'action': <'{a}'>")), "{a}: {all}");
    }
    for x in ["app.edge-content", "No Model", "Content Popover"] {
        assert!(!all.contains(x), "{x}: {all}");
    }
    let line =
        "not exported: menu button Some(\"Content Popover\") (not in a header bar or toolbar)";
    assert!(app.module().contains(line), "{line}:\n{}", app.module());
    nothing_of_the_custom_popovers(&s);
    healthy(&app);
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn a_replaced_popover_or_a_new_popover_model_refills() {
    let s = Session::up("yelp-refill");
    let app = launch(&s, "yelp-refill", &[]);
    wait_export(&s, &app, "win.yelp-window-new", true);

    // A new GtkPopoverMenu on the primary button (notify::popover).
    act(&s, &app, "test-replace-popover", "REPLACED");
    wait_export(&s, &app, "win.yelp-replaced", true);
    wait_export(&s, &app, "win.yelp-window-new", false);
    assert_eq!(
        top_items(&s, yelp::ID, yelp::MENUBAR),
        [want("Yelp Fixture", Some("app"))]
    );

    // A new model on that popover itself (the popover's
    // notify::menu-model; the button notifies nothing).
    act(&s, &app, "test-swap-model", "SWAPPED 1");
    wait_export(&s, &app, "win.yelp-swapped", true);
    wait_export(&s, &app, "win.yelp-replaced", false);

    // A plain GtkPopover: the button has no menu any more.
    act(&s, &app, "test-plain-popover", "PLAIN");
    assert!(
        wait_for(5, || top_dicts(&s, yelp::ID, yelp::MENUBAR)
            .is_empty()
            .then_some(()))
        .is_some(),
        "{}\nmodule:\n{}",
        all(&s),
        app.module()
    );

    // A GtkPopoverMenu without a model: once its refill has run (that
    // refill is what watches it), still nothing; then it gets one.
    act_and_settle(&s, &app, "test-empty-popover-menu", "EMPTY-POPOVER-MENU");
    assert!(
        top_dicts(&s, yelp::ID, yelp::MENUBAR).is_empty(),
        "{}\nmodule:\n{}",
        all(&s),
        app.module()
    );
    act(&s, &app, "test-swap-model", "SWAPPED 2");
    wait_export(&s, &app, "win.yelp-swapped", true);
    assert_eq!(
        top_items(&s, yelp::ID, yelp::MENUBAR),
        [want("Yelp Fixture", Some("app"))]
    );
    nothing_of_the_custom_popovers(&s);
    healthy(&app);
}
