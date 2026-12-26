//! Nested-shell integration tests: which widget and which window the
//! exported menus come from. A proxy follows its menu to the widget that
//! owns it now (review RA-1), and the menubar shows the active window's
//! menus, never a background window's (RA-2). Only harmless fixture
//! actions are activated (rule R1).
//!
//! Ignored by default (nested headless gnome-shell, gjs, dbus-daemon,
//! gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test fixture_windows -- --ignored --test-threads=1

mod support;

use support::fixture::{self, app_action, count, top_labels, win_action};
use support::{Session, wait_for};

const FULL: [&str; 4] = ["Menus Fixture", "View Options", "", "Edit"];

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn a_proxy_activates_the_widget_that_owns_its_menu_now() {
    let s = Session::up("retarget");
    let app = fixture::launch(&s, "retarget", &[], true);
    win_action(&s, "efny.edit.copy", "[]").unwrap();
    assert!(app.wait_output("FIXTURE ACTIVATED edit.copy", 5));

    // The app replaces the Edit menu button that carries the `edit` group
    // (the old one stays alive, detached); a refill follows (here from a
    // model change; until then the proxy still names the old one).
    app_action(&s, "test-replace-edit");
    assert!(app.wait_output("FIXTURE EDIT REPLACED", 5));
    app_action(&s, "test-mutate");
    let refilled = || {
        fixture::menus(&s, fixture::ID, fixture::MENUBAR)
            .contains("'label': <'By Size'>")
            .then_some(())
    };
    assert!(wait_for(5, refilled).is_some(), "{}", app.module());
    assert_eq!(top_labels(&s), FULL, "the same menus");

    win_action(&s, "efny.edit.copy", "[]").unwrap();
    assert!(
        app.wait_output("FIXTURE ACTIVATED edit.copy NEW", 5),
        "the new widget's handler:\n{}\nmodule:\n{}",
        app.output(),
        app.module()
    );
    assert_eq!(
        count(&app, "ACTIVATED edit.copy"),
        1,
        "the old widget ran again"
    );
    assert!(
        app.module().contains("efny.edit.copy: re-targeted"),
        "{}",
        app.module()
    );
    assert!(app.alive());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn the_menubar_shows_the_active_window_not_a_background_one() {
    let s = Session::up("twowin");
    let app = fixture::launch(&s, "twowin", &[], true);
    assert_eq!(top_labels(&s), FULL);

    // A second window opens and is active: its menus only.
    app_action(&s, "test-second-window");
    assert!(
        app.wait_output("FIXTURE SECOND READY", 20),
        "{}",
        app.output()
    );
    let second = || {
        (top_labels(&s) == ["Menus Fixture"]
            && fixture::menus(&s, fixture::ID, fixture::MENUBAR).contains("Second Only"))
        .then_some(())
    };
    assert!(
        wait_for(5, second).is_some(),
        "{:?}\n{}",
        top_labels(&s),
        app.module()
    );

    // A model only the first (background) window shows changes: the
    // menubar keeps the active window's menus.
    app_action(&s, "test-active");
    assert!(
        app.wait_output("FIXTURE ACTIVE Second", 5),
        "{}",
        app.output()
    );
    let mark = app.module().len();
    app_action(&s, "test-mutate");
    assert!(app.wait_output("FIXTURE MUTATED", 5));
    // The module has handled the change (refilled, or deferred it).
    let handled = || {
        let log = app.module();
        let after = log.get(mark..).unwrap_or_default();
        (after.contains("refresh deferred") || after.contains("refresh: ")).then_some(())
    };
    assert!(wait_for(5, handled).is_some(), "{}", app.module());
    assert!(second().is_some(), "{:?}", top_labels(&s));
    assert!(
        app.module()[mark..].contains("refresh deferred: not the active window"),
        "{}",
        app.module()
    );
    let menus = fixture::menus(&s, fixture::ID, fixture::MENUBAR);
    assert!(!menus.contains("By Size"), "{menus}");

    // The first window is active again: its menus, with the change.
    app_action(&s, "test-close-second");
    assert!(app.wait_output("FIXTURE SECOND CLOSED", 5));
    app_action(&s, "test-active");
    assert!(
        app.wait_output("FIXTURE ACTIVE Fixture", 5),
        "{}",
        app.output()
    );
    assert!(
        wait_for(5, || (top_labels(&s) == FULL).then_some(())).is_some(),
        "{:?}\n{}",
        top_labels(&s),
        app.module()
    );
    let menus = fixture::menus(&s, fixture::ID, fixture::MENUBAR);
    assert!(menus.contains("'label': <'By Size'>"), "{menus}");
    assert!(!menus.contains("Second Only"), "{menus}");
    assert!(app.alive());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}
