//! Nested-shell integration tests: an app with a menubar of its own (set
//! before its first window, or after the module exported one) is left
//! alone, and its windows get their show-menubar back (review RA-3); a
//! show-menubar TRUE the app sets while the module is active is hidden
//! again and given back on stand-down (RA-4). Only harmless fixture
//! actions are activated (rule R1).
//!
//! The window's show-menubar is TRUE before the module runs (GTK 4's
//! default is FALSE), so that giving it back is observable.
//!
//! Ignored by default (nested headless gnome-shell, gjs, dbus-daemon,
//! gdbus). Run:
//!
//!   cargo build -p gtk4-menus && \
//!   cargo test -p gtk4-menus --test fixture_standdown -- --ignored --test-threads=1

mod support;

use support::fixture::{self, Top, fresh_dump};
use support::{App, Session};

const BAR: &str = "GtkPopoverMenuBar";

fn has_bar(tree: &[String]) -> bool {
    tree.iter().any(|l| l.contains(BAR))
}

/// The app's own menubar, as exported: one unmarked item.
fn own(label: &str) -> Vec<Top> {
    vec![Top {
        label: label.into(),
        source: None,
        role: None,
    }]
}

/// The control run (no module) of `env`: its first dump, and the dump
/// after the app set its own menubar.
type Dump = (String, Vec<String>);
fn control(s: &Session, env: &[(&str, &str)]) -> (Dump, Dump) {
    let app = fixture::launch(s, "control", env, false);
    let first = fixture::dump(&app);
    let after = fresh_dump(s, &app, "test-own-menubar");
    app.close();
    (first, after)
}

/// The app sets its own menubar: the module stands down, the export is
/// the app's, show-menubar is TRUE again and the tree is the control's
/// but for one empty, zero-height GtkPopoverMenuBar. GTK 4.22 keeps the
/// menubar a window realized with as its in-window model (the control
/// shows no bar for the later one either); the module empties its own on
/// stand-down, so nothing of it is drawn.
fn own_menubar_later(s: &Session, app: &App, control_after: &Dump) {
    let (show, tree) = fresh_dump(s, app, "test-own-menubar");
    assert!(
        app.output().contains("FIXTURE OWN SET show=true"),
        "{}",
        app.output()
    );
    assert!(
        app.module()
            .contains("standing down: the app replaced the menubar"),
        "{}",
        app.module()
    );
    assert_eq!(
        fixture::top_items(s, fixture::ID, fixture::MENUBAR),
        own("Own")
    );
    assert_eq!(show, "true", "show-menubar given back");
    assert!(
        !has_bar(&control_after.1),
        "GTK shows no bar for a later menubar"
    );
    let bars: Vec<usize> = (0..tree.len()).filter(|i| tree[*i].contains(BAR)).collect();
    assert_eq!(bars.len(), 1, "{tree:#?}");
    let bar = &tree[bars[0]];
    assert!(bar.ends_with("x0"), "zero height: {bar}");
    let depth = |l: &str| l.len() - l.trim_start().len();
    assert!(
        tree.get(bars[0] + 1)
            .is_none_or(|next| depth(next) <= depth(bar)),
        "empty: {tree:#?}"
    );
    let mut without = tree.clone();
    without.remove(bars[0]);
    assert_eq!((show, without), *control_after);
    assert_eq!(s.window_of(app.pid).menubar, fixture::MENUBAR);
    assert!(app.alive());
    assert!(!app.module().contains("PANIC"), "{}", app.module());
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn an_app_with_its_own_menubar_from_startup_is_left_alone() {
    let s = Session::up("own-early");
    let env = [
        ("FIXTURE_DUMP", "1"),
        ("FIXTURE_OWN_MENUBAR", "startup"),
        ("FIXTURE_SHOW_MENUBAR", "construct"),
    ];
    let c = fixture::launch(&s, "control", &env, false);
    let (control_show, control_tree) = fixture::dump(&c);
    c.close();
    assert_eq!(control_show, "true");
    assert!(has_bar(&control_tree), "the control shows its menubar");

    let app = fixture::launch(&s, "module", &env, true);
    let log = app.module();
    assert!(
        log.contains("standing down: the app has its own menubar"),
        "{log}"
    );
    assert!(!log.contains("menubar set on the app"), "{log}");
    assert_eq!(s.window_of(app.pid).menubar, fixture::MENUBAR);
    assert_eq!(
        fixture::top_items(&s, fixture::ID, fixture::MENUBAR),
        own("Own Early")
    );
    let all = fixture::menus(&s, fixture::ID, fixture::MENUBAR);
    assert!(!all.contains("x-efny"), "no marker: {all}");
    assert!(!all.contains("efny."), "no proxy: {all}");
    let (show, tree) = fixture::dump(&app);
    assert_eq!(show, "true", "show-menubar untouched");
    assert_eq!(tree, control_tree, "widget tree equals the control's");
    assert!(app.alive());
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn a_menubar_set_after_the_export_replaces_ours_and_show_menubar_comes_back() {
    let s = Session::up("own-late");
    let env = [("FIXTURE_DUMP", "1"), ("FIXTURE_SHOW_MENUBAR", "construct")];
    let ((control_show, control_tree), control_after) = control(&s, &env);
    assert_eq!(control_show, "true");
    assert!(!has_bar(&control_tree), "no app menubar: nothing to show");

    let app = fixture::launch(&s, "module", &env, true);
    let top = fixture::top_items(&s, fixture::ID, fixture::MENUBAR);
    assert_eq!(top.len(), 4, "{top:?}");
    assert!(top.iter().all(|t| t.source == Some(fixture::mark())));
    let (show, tree) = fixture::dump(&app);
    assert_eq!(show, "false", "hidden while the module exports");
    assert!(!has_bar(&tree));
    assert_eq!(tree, control_tree);
    own_menubar_later(&s, &app, &control_after);
}

#[test]
#[ignore = "nested gnome-shell; see the file's doc comment for the command"]
fn show_menubar_set_by_the_app_after_joining_is_hidden_then_given_back() {
    let s = Session::up("show-late");
    let env = [("FIXTURE_DUMP", "1"), ("FIXTURE_SHOW_MENUBAR", "late")];
    let ((control_show, control_tree), control_after) = control(&s, &env);
    assert_eq!(control_show, "true");

    let app = fixture::launch(&s, "module", &env, true);
    let (show, tree) = fixture::dump(&app);
    assert_eq!(show, "false", "the app's TRUE is hidden again");
    assert!(
        !has_bar(&tree),
        "the exported menus are not drawn in the window"
    );
    assert_eq!(tree, control_tree);
    assert!(
        app.module()
            .contains("show-menubar true set by the app (given back on stand-down)\n"),
        "{}",
        app.module()
    );
    assert_eq!(
        fixture::top_items(&s, fixture::ID, fixture::MENUBAR).len(),
        4
    );
    own_menubar_later(&s, &app, &control_after);
}
