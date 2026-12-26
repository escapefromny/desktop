use std::collections::HashMap;

use super::fake::{FakeTree, ROLE_DIALOG};
use crate::atspi::{find_apps, find_frame, AtspiError, CallError, NodeRef};

#[tokio::test]
async fn finds_the_app_by_pid_not_by_name() {
    let t = FakeTree::new();
    t.app(":1.1", 100, "org.example.Other");
    let mine = t.app(":1.2", 200, "gnome-text-editor");
    let apps = find_apps(&t, &mut HashMap::new(), 200, "org.gnome.TextEditor")
        .await
        .unwrap();
    assert_eq!(apps, vec![mine]);
}

#[tokio::test]
async fn pools_every_app_of_the_pid() {
    let t = FakeTree::new();
    let a = t.app(":1.1", 100, "a");
    let b = t.app(":1.2", 100, "a");
    let apps = find_apps(&t, &mut HashMap::new(), 100, "").await.unwrap();
    assert_eq!(apps, vec![a, b]);
}

#[tokio::test]
async fn caches_pids_by_bus_name() {
    let t = FakeTree::new();
    t.app(":1.1", 100, "a");
    t.app(":1.2", 200, "b");
    let mut pids = HashMap::new();
    find_apps(&t, &mut pids, 200, "").await.unwrap();
    assert_eq!(t.count("pid_of"), 2);
    find_apps(&t, &mut pids, 100, "").await.unwrap();
    assert_eq!(t.count("pid_of"), 2, "second lookup must use the cache");
}

#[tokio::test]
async fn skips_an_app_that_left_during_the_lookup() {
    let t = FakeTree::new();
    t.app(":1.1", 100, "a");
    let mine = t.app(":1.2", 200, "b");
    // Still listed by the registry, but its name has no owner any more.
    t.drop_owner(":1.1");
    let apps = find_apps(&t, &mut HashMap::new(), 200, "").await.unwrap();
    assert_eq!(apps, vec![mine]);
}

/// The review's two-instance case (A1-2): instance 1 is on the registry
/// with Name equal to the app id; instance 2 (the focused window's pid) has
/// accessibility off. Instance 1 must not be taken.
#[tokio::test]
async fn an_app_of_another_pid_is_never_taken_whatever_its_name() {
    let t = FakeTree::new();
    t.app(":1.1", 100, "probe_gtk4.py");
    for app_id in ["probe_gtk4.py", "PROBE_gtk4.py.desktop", ""] {
        let err = find_apps(&t, &mut HashMap::new(), 555, app_id)
            .await
            .unwrap_err();
        assert_eq!(
            err,
            AtspiError::NoApp {
                pid: 555,
                app_id: app_id.into()
            }
        );
    }
    assert_eq!(t.count("name"), 0, "names are not even read");
}

#[tokio::test]
async fn no_match_is_no_app() {
    let t = FakeTree::new();
    t.app(":1.1", 100, "a");
    let err = find_apps(&t, &mut HashMap::new(), 7, "").await.unwrap_err();
    assert_eq!(
        err,
        AtspiError::NoApp {
            pid: 7,
            app_id: String::new()
        }
    );
    // pid 0 (unknown) with no app id never matches anything.
    let err = find_apps(&t, &mut HashMap::new(), 0, "").await.unwrap_err();
    assert!(matches!(err, AtspiError::NoApp { pid: 0, .. }));
}

#[tokio::test]
async fn a_broken_bus_is_a_bus_error() {
    let t = FakeTree::new();
    t.fail(
        "children",
        &NodeRef::registry(),
        CallError::Transport("eof".into()),
    );
    let err = find_apps(&t, &mut HashMap::new(), 1, "").await.unwrap_err();
    assert!(matches!(err, AtspiError::Bus(_)), "{err:?}");
}

#[tokio::test]
async fn one_frame_is_taken_whatever_its_title_but_only_exact_if_it_matches() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    t.node(&app, "/d", ROLE_DIALOG, "Preferences", None);
    let f = t.frame(&app, "/f", "Old title", &[]);
    let one = std::slice::from_ref(&app);
    let m = find_frame(&t, one, "New title").await.unwrap();
    assert_eq!((m.frame, m.exact), (f.clone(), false));
    let m = find_frame(&t, one, "").await.unwrap();
    assert_eq!(
        (m.frame, m.exact),
        (f.clone(), false),
        "no title: not exact"
    );
    let m = find_frame(&t, one, "Old title").await.unwrap();
    assert_eq!((m.frame, m.exact), (f, true));
}

/// A1-3: a one-window app whose focused toplevel is a dialog (role DIALOG,
/// titled like the window) is not mapped to the main frame.
#[tokio::test]
async fn a_focused_dialog_is_not_its_apps_frame() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    t.frame(&app, "/f", "Document", &["win.save"]);
    t.node(&app, "/d", ROLE_DIALOG, "Save As", None);
    assert_eq!(
        find_frame(&t, &[app], "Save As").await.unwrap_err(),
        AtspiError::NoFrame
    );
}

#[tokio::test]
async fn no_frame_is_an_error() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    t.node(&app, "/d", ROLE_DIALOG, "About", None);
    assert_eq!(
        find_frame(&t, &[app], "x").await.unwrap_err(),
        AtspiError::NoFrame
    );
}

#[tokio::test]
async fn several_frames_pick_the_exact_title() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    t.frame(&app, "/f1", "Doc 1", &[]);
    let f2 = t.frame(&app, "/f2", "Doc 2", &[]);
    let m = find_frame(&t, &[app], "Doc 2").await.unwrap();
    assert_eq!((m.frame, m.exact), (f2, true));
}

#[tokio::test]
async fn several_frames_without_a_unique_title_match_never_guess() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    t.frame(&app, "/f1", "Doc", &[]);
    t.frame(&app, "/f2", "Doc", &[]);
    t.frame(&app, "/f3", "Other", &[]);
    let none = find_frame(&t, std::slice::from_ref(&app), "Missing")
        .await
        .unwrap_err();
    assert_eq!(
        none,
        AtspiError::AmbiguousFrame {
            title: "Missing".into(),
            frames: 3,
            title_matches: 0
        }
    );
    let two = find_frame(&t, &[app], "Doc").await.unwrap_err();
    assert_eq!(
        two,
        AtspiError::AmbiguousFrame {
            title: "Doc".into(),
            frames: 3,
            title_matches: 2
        }
    );
}

#[tokio::test]
async fn frames_of_two_apps_of_one_pid_are_pooled() {
    let t = FakeTree::new();
    let a = t.app(":1.1", 100, "a");
    let b = t.app(":1.2", 100, "a");
    t.frame(&a, "/f1", "One", &[]);
    let f2 = t.frame(&b, "/f2", "Two", &[]);
    assert_eq!(find_frame(&t, &[a, b], "Two").await.unwrap().frame, f2);
}

#[tokio::test]
async fn a_child_whose_role_fails_is_skipped() {
    let t = FakeTree::new();
    let app = t.app(":1.1", 100, "a");
    let bad = t.frame(&app, "/bad", "x", &[]);
    let good = t.frame(&app, "/good", "y", &[]);
    t.fail("role", &bad, CallError::NotSupported("gone".into()));
    assert_eq!(
        find_frame(&t, &[app], "whatever").await.unwrap().frame,
        good
    );
}
