use super::client::{fake, setup};
use super::fake::ROLE_PANEL;
use crate::atspi::{classify_error_name, AtspiError, CallError, WindowInfo};

#[tokio::test]
async fn a_vanished_cached_node_triggers_one_new_walk() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    // A tab closed: the child is gone from the tree.
    fake(&s).remove(&s.child);
    let snap = s.client.actions(&s.win).await.unwrap();
    assert!(snap.walk.is_some(), "re-walked after the stale node failed");
    assert!(!snap.has("child.poke"));
    assert!(snap.has("win.open"));
}

/// A1-6: a node created after the walk (a new tab) is not seen by the
/// cheap menu-open read, nor by the answer to the next focus (B1-13: from
/// the cached nodes), but the walk after that focus finds it.
#[tokio::test]
async fn a_new_tab_is_found_after_the_next_focus() {
    let s = setup();
    let first = s.client.focus_in(&s.win).await.unwrap();
    assert!(first.walk.is_some() && !first.has("tab.reload"));
    fake(&s).node(&s.frame, "/tab2", ROLE_PANEL, "", Some(&["tab.reload"]));
    assert!(!s.client.actions(&s.win).await.unwrap().has("tab.reload"));
    let refocused = s.client.focus_in(&s.win).await.unwrap();
    assert!(refocused.walk.is_none(), "answered from the cache");
    let walked = s.client.rewalk(&s.win).await.unwrap();
    assert!(walked.walk.is_some() && walked.has("tab.reload"));
    let read = s.client.actions(&s.win).await.unwrap();
    assert!(read.walk.is_none() && read.has("tab.reload"));
    // forget still forces a walk on the next use too.
    s.client.forget(s.win.pid, s.win.window_id).await;
    assert!(s.client.actions(&s.win).await.unwrap().walk.is_some());
}

/// focus_in maps the window like any first use, errors included.
#[tokio::test]
async fn focus_in_reports_mapping_errors() {
    let s = setup();
    let gone = WindowInfo {
        pid: 9,
        ..s.win.clone()
    };
    assert!(matches!(
        s.client.focus_in(&gone).await.unwrap_err(),
        AtspiError::NoApp { pid: 9, .. }
    ));
}

#[tokio::test]
async fn a_closed_window_or_exited_app_is_an_error_not_stale_data() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).remove(&s.frame);
    assert_eq!(
        s.client.actions(&s.win).await.unwrap_err(),
        AtspiError::NoFrame
    );
    fake(&s).remove_app(":1.5");
    assert!(matches!(
        s.client.actions(&s.win).await.unwrap_err(),
        AtspiError::NoApp { pid: 42, .. }
    ));
    assert!(matches!(
        s.client.activate(&s.win, "win.open").await.unwrap_err(),
        AtspiError::NoApp { .. }
    ));
}

/// A1-2 through the client: the focused window's process is not on the
/// registry, another process's app has the app id as its Name. Nothing is
/// mapped and nothing runs.
#[tokio::test]
async fn a_window_whose_process_is_not_on_the_bus_runs_nothing() {
    let s = setup();
    let other = WindowInfo {
        pid: 555,
        app_id: "fixture".into(),
        ..s.win.clone()
    };
    let no_app = AtspiError::NoApp {
        pid: 555,
        app_id: "fixture".into(),
    };
    assert_eq!(s.client.actions(&other).await.unwrap_err(), no_app);
    assert_eq!(
        s.client.activate(&other, "win.open").await.unwrap_err(),
        no_app
    );
    assert!(fake(&s).done().is_empty());
    assert_eq!(fake(&s).count("do_action"), 0);
}

/// A1-3: one frame whose Name is not the window's title (a second window
/// focused before its frame registered) is used, but not cached: the next
/// call maps again, and finds the right frame once it is there.
#[tokio::test]
async fn a_title_mismatch_is_used_once_and_not_cached() {
    let s = setup();
    let second = WindowInfo {
        window_id: 8,
        title: "Second".into(),
        ..s.win.clone()
    };
    let first = s.client.actions(&second).await.unwrap();
    assert!(first.walk.is_some());
    assert_eq!(s.client.frame(&second).await.unwrap(), s.frame);
    let again = s.client.actions(&second).await.unwrap();
    assert!(again.walk.is_some(), "mapped and walked again");
    // Its frame registers: now there are two and the title picks it.
    let app = crate::atspi::NodeRef::new(":1.5", super::fake::ROOT);
    let f2 = fake(&s).frame(&app, "/f2", "Second", &["win.second"]);
    let snap = s.client.actions(&second).await.unwrap();
    assert!(snap.has("win.second") && !snap.has("win.open"));
    assert_eq!(s.client.frame(&second).await.unwrap(), f2);
    let cached = s.client.actions(&second).await.unwrap();
    assert!(cached.walk.is_none(), "an exact match is cached");
    // The matching window itself was always exact.
    s.client.actions(&s.win).await.unwrap();
    assert!(s.client.actions(&s.win).await.unwrap().walk.is_none());
}

/// A1-3: the focused window is the app's dialog: no frame, nothing runs.
#[tokio::test]
async fn a_focused_dialog_gets_no_frame_actions() {
    let s = setup();
    let app = crate::atspi::NodeRef::new(":1.5", super::fake::ROOT);
    fake(&s).node(&app, "/dlg", super::fake::ROLE_DIALOG, "Preferences", None);
    let dlg = WindowInfo {
        window_id: 9,
        title: "Preferences".into(),
        ..s.win.clone()
    };
    assert_eq!(
        s.client.actions(&dlg).await.unwrap_err(),
        AtspiError::NoFrame
    );
    assert_eq!(
        s.client.activate(&dlg, "win.open").await.unwrap_err(),
        AtspiError::NoFrame
    );
    assert!(fake(&s).done().is_empty());
}

#[tokio::test]
async fn activation_retries_once_after_a_stale_node() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).remove(&s.child);
    fake(&s).set_actions(&s.frame, &["child.poke"]);
    let done = s.client.activate(&s.win, "child.poke").await.unwrap();
    assert_eq!((done.node, done.index), (s.frame.clone(), 0));
}

#[tokio::test]
async fn a_node_failing_on_every_read_is_left_out_by_the_new_walk() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).fail("actions", &s.child, CallError::Gone("flapping".into()));
    let snap = s.client.actions(&s.win).await.unwrap();
    assert!(snap.walk.is_some());
    assert!(!snap.has("child.poke"));
    assert!(snap.has("win.open"));
}

#[tokio::test]
async fn a_tree_that_changes_under_both_attempts_gives_window_changed() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    // The cached read fails; the new walk reads the frame once (allowed),
    // and the read right after it fails again.
    let gone = || Some(CallError::NotSupported("gone".into()));
    fake(&s).script("actions", &s.frame, vec![gone(), None, gone()]);
    let err = s.client.activate(&s.win, "win.open").await.unwrap_err();
    assert_eq!(err, AtspiError::WindowChanged);
    assert!(fake(&s).done().is_empty());
}

#[tokio::test]
async fn transport_errors_surface_as_bus_errors_and_drop_the_entry() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).fail("actions", &s.frame, CallError::Transport("eof".into()));
    assert!(matches!(
        s.client.actions(&s.win).await.unwrap_err(),
        AtspiError::Bus(_)
    ));
    assert!(matches!(
        s.client.activate(&s.win, "win.open").await.unwrap_err(),
        AtspiError::Bus(_)
    ));
    fake(&s).clear_failures();
    fake(&s).reset_counts();
    let snap = s.client.actions(&s.win).await.unwrap();
    assert!(snap.walk.is_some(), "the entry was dropped");
}

#[tokio::test]
async fn do_action_false_is_refused() {
    let s = setup();
    fake(&s).answer_do_action(Ok(false));
    assert_eq!(
        s.client.activate(&s.win, "win.open").await.unwrap_err(),
        AtspiError::ActionRefused("win.open".into())
    );
}

#[tokio::test]
async fn a_failed_do_action_is_not_retried() {
    let s = setup();
    s.client.actions(&s.win).await.unwrap();
    fake(&s).reset_counts();
    fake(&s).answer_do_action(Err(CallError::Transport("timeout".into())));
    let err = s.client.activate(&s.win, "win.open").await.unwrap_err();
    assert!(matches!(err, AtspiError::Call(_)), "{err:?}");
    assert_eq!(fake(&s).count("do_action"), 1);
}

#[test]
fn error_names_are_classified() {
    let gone = ["UnknownObject", "ServiceUnknown", "NameHasNoOwner"];
    let unsupported = ["UnknownMethod", "UnknownInterface", "UnknownProperty"];
    let transport = ["Disconnected"];
    // A1-5: a reply that never came is that app's timeout, not the bus's.
    let timeout = ["NoReply", "Timeout"];
    for (names, check) in [
        (
            &gone[..],
            (|e: &CallError| matches!(e, CallError::Gone(_))) as fn(&CallError) -> bool,
        ),
        (&unsupported[..], |e| {
            matches!(e, CallError::NotSupported(_))
        }),
        (&transport[..], |e| matches!(e, CallError::Transport(_))),
        (&timeout[..], |e| matches!(e, CallError::Timeout(_))),
    ] {
        for n in names {
            let e = classify_error_name(&format!("org.freedesktop.DBus.Error.{n}"), "m".into());
            assert!(check(&e), "{n}: {e:?}");
        }
    }
    let other = classify_error_name("org.gtk.GDBus.Error", "x".into());
    assert_eq!(other, CallError::Other("org.gtk.GDBus.Error: x".into()));
}

#[test]
fn errors_read_clearly() {
    let e = AtspiError::AmbiguousFrame {
        title: "Doc".into(),
        frames: 3,
        title_matches: 2,
    };
    assert_eq!(
        e.to_string(),
        "3 frames, 2 titled \"Doc\": not guessing which"
    );
    assert_eq!(
        AtspiError::ActionAbsent("win.x".into()).to_string(),
        "action win.x is not available now"
    );
}
