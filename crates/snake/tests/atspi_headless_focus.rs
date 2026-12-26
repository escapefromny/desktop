//! A1-1 against real GTK4 apps: widget-scoped actions (select-all, copy)
//! reach the focused widget only. Headless gnome-shell with a virtual
//! keyboard (tests/atspi_support/keyboard.rs), private buses. Opt-in:
//! `SNAKE_HEADLESS_TESTS=1 cargo test --test atspi_headless_focus -- --ignored --nocapture`.

// `atspi::deadline` re-exports `crate::app_call::within`.
#[allow(dead_code)]
#[path = "../src/app_call/within.rs"]
mod app_call;
#[allow(dead_code, unused_imports)]
#[path = "../src/atspi/mod.rs"]
mod atspi;
mod atspi_support;

use std::time::Duration;

use atspi::{AtspiClient, AtspiError, FocusRefusal, NodeRef, WindowInfo};
use atspi_support::keyboard::{Keyboard, ESCAPE, SUPER};
use atspi_support::settle::{diagnose, settle_focus, tap_until};
use atspi_support::{a11y, enabled, Display, Fixture, Harness, APP_ID, TITLE};

/// How long a window gets to settle under the shell (A1-18).
const SETTLE: Duration = Duration::from_secs(20);

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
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

/// The fixture's window with the keyboard (the shell holds it at start):
/// the overview closed, the frame ACTIVE and GTK's focus on the text view,
/// held for 300 ms (A1-18: the shell may open its overview after the
/// window first got the keyboard).
fn focused_fixture() -> Option<(Harness, Keyboard, Fixture)> {
    if !enabled() {
        eprintln!("skipped: set SNAKE_HEADLESS_TESTS=1");
        return None;
    }
    let mut h = Harness::start(Display::Shell)?;
    let kb = h.keyboard();
    let f = h.spawn_fixture("gtk4");
    let ((bus, frame), _) = h.wait_frame(f.pid);
    if let Err(e) = settle_focus(&h, &kb, &bus, &frame, SETTLE, || f.lines()) {
        panic!("fixture: {e}");
    }
    // The window just got the keyboard. GTK sometimes drops a select-all
    // made in the first moments after that (focus.rs, Timeouts::settle);
    // the client settles only when it saw the window inactive, and here it
    // has not seen it yet, so the test lets the window settle itself.
    std::thread::sleep(Duration::from_millis(500));
    Some((h, kb, f))
}

fn selections(f: &Fixture) -> Vec<String> {
    f.lines()
        .into_iter()
        .filter(|l| l.starts_with("sel:"))
        .collect()
}

/// The review's probe: Entry, selectable Label (before the TextView in
/// walk order) and a focused TextView. Uses only the API 4ebe5d3 had.
#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn select_all_and_copy_reach_the_focused_text_view_only() {
    let Some((h, _kb, f)) = focused_fixture() else {
        return;
    };
    rt().block_on(async {
        let c = client(&h).await;
        let w = win(f.pid);
        // As production does: the focus is captured on FocusChanged, then
        // the menu reads the actions.
        c.focus_in(&w).await.unwrap();
        let snap = c.actions(&w).await.unwrap();
        let Some(loc) = snap.actions.get("selection.select-all") else {
            let ((bus, frame), _) = h.wait_frame(f.pid);
            panic!(
                "no selection.select-all (focus {:?}): {}",
                snap.focus,
                diagnose(&h, &bus, &frame, &f.lines())
            );
        };
        eprintln!(
            "select-all on {} (also_on {:?})",
            snap.nodes[loc.node].node, loc.also_on
        );
        c.activate(&w, "selection.select-all").await.unwrap();
        assert!(
            f.wait_line("sel:TextView:textview text", 1),
            "{:?}",
            f.lines()
        );
        c.activate(&w, "clipboard.copy").await.unwrap();
        assert!(f.wait_line("clipboard=textview text", 1), "{:?}", f.lines());
    });
    assert_eq!(
        selections(&f),
        ["sel:TextView:textview text"],
        "{:?}",
        f.lines()
    );
    h.shutdown().unwrap();
}

/// Focus capture across a shell surface (the overview takes the keyboard
/// like a shell menu) and a focus move inside the window.
#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn the_focus_is_captured_at_focus_in_and_rechecked() {
    let Some((h, kb, f)) = focused_fixture() else {
        return;
    };
    let a11y_c = a11y::connect(&h.a11y_address).unwrap();
    let rt = rt();
    let c = rt.block_on(client(&h));
    let w = win(f.pid);
    let snap = rt.block_on(c.focus_in(&w)).unwrap();
    let frame = rt.block_on(c.frame(&w)).unwrap();
    let focused = a11y::focused_under(&a11y_c, &frame.bus_name, &frame.path).unwrap();
    eprintln!(
        "GTK reports FOCUSED: {focused:?}; captured {:?}",
        snap.focus
    );
    assert_eq!(focused.len(), 1, "GTK marks one node");
    let text = NodeRef::new(focused[0].0.clone(), focused[0].1.clone());
    assert_eq!(snap.focus, Some(text.clone()));
    let on =
        |s: &atspi::ActionSnapshot, n: &str| s.actions.get(n).map(|l| s.nodes[l.node].node.clone());
    assert_eq!(on(&snap, "selection.select-all"), Some(text.clone()));

    // The overview takes the keyboard: GTK clears every FOCUSED and the
    // frame's ACTIVE; the capture stands and the action reaches the view.
    assert!(tap_until(&kb, SUPER, || f
        .lines()
        .last()
        .is_some_and(|l| l == "active=False")));
    assert!(a11y::focused_under(&a11y_c, &frame.bus_name, &frame.path)
        .unwrap()
        .is_empty());
    assert_eq!(
        a11y::state(&a11y_c, &frame.bus_name, &frame.path).unwrap() & a11y::STATE_ACTIVE,
        0
    );
    let snap = rt.block_on(c.actions(&w)).unwrap();
    assert_eq!(on(&snap, "selection.select-all"), Some(text.clone()));
    // GTK ignores select-all while the window is inactive (DoAction would
    // answer true and select nothing), so the client does not send it...
    assert_eq!(
        rt.block_on(c.activate(&w, "selection.select-all"))
            .unwrap_err(),
        AtspiError::NotOnFocus {
            action: "selection.select-all".into(),
            why: FocusRefusal::WindowInactive,
        }
    );
    assert!(selections(&f).is_empty());
    // ...but waits for the keyboard to come back, as when snake's menu
    // closes: Escape leaves the overview during the call.
    let done = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            kb.tap(ESCAPE);
        });
        rt.block_on(c.activate(&w, "selection.select-all"))
    })
    .unwrap();
    assert_eq!(done.node, text);
    assert!(
        f.wait_line("sel:TextView:textview text", 1),
        "{:?}",
        f.lines()
    );
    assert!(f.active());

    // The focus moves to the Entry inside the active window (no
    // FocusChanged): GTK's Entry lists no widget actions, so none is
    // offered, though the labels still list them.
    rt.block_on(c.activate(&w, "win.focus-entry")).unwrap();
    assert!(f.wait_line("focus=Text", 1), "{:?}", f.lines());
    let snap = rt.block_on(c.actions(&w)).unwrap();
    assert_eq!(snap.focus, None, "{snap:?}");
    assert!(!snap.has("selection.select-all") && !snap.has("clipboard.copy"));
    assert_eq!(
        rt.block_on(c.activate(&w, "selection.select-all"))
            .unwrap_err(),
        AtspiError::ActionAbsent("selection.select-all".into())
    );
    // And it stays so while a shell surface has the keyboard.
    assert!(tap_until(&kb, SUPER, || f
        .lines()
        .last()
        .is_some_and(|l| l == "active=False")));
    assert!(!rt
        .block_on(c.actions(&w))
        .unwrap()
        .has("selection.select-all"));
    drop(c);
    drop(rt);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        selections(&f),
        ["sel:TextView:textview text"],
        "{:?}",
        f.lines()
    );
    h.shutdown().unwrap();
}

/// The review's real case: GNOME Text Editor's header-bar title label
/// lists selection.select-all before the document's text view in walk
/// order. It must resolve to the focused text view.
#[test]
#[ignore = "headless gnome-shell; SNAKE_HEADLESS_TESTS=1"]
fn text_editor_select_all_resolves_to_the_document() {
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
    let kb = h.keyboard();
    let pid = h.spawn_app(&[app], &[]);
    let ((bus, path), _) = h.wait_frame(pid);
    let a11y_c = a11y::connect(&h.a11y_address).unwrap();
    if let Err(e) = settle_focus(&h, &kb, &bus, &path, SETTLE, Vec::new) {
        panic!("Text Editor: {e}");
    }
    let title = a11y::name(&a11y_c, &bus, &path).unwrap();
    let w = WindowInfo {
        window_id: 1,
        pid,
        app_id: "org.gnome.TextEditor".into(),
        title,
    };
    let rt = rt();
    let c = rt.block_on(client(&h));
    let snap = rt.block_on(c.focus_in(&w)).unwrap();
    let focused = a11y::focused_under(&a11y_c, &bus, &path).unwrap();
    let Some(loc) = snap.actions.get("selection.select-all").cloned() else {
        panic!(
            "no selection.select-all (focus {:?}): {}",
            snap.focus,
            diagnose(&h, &bus, &path, &[])
        );
    };
    let node = snap.nodes[loc.node].clone();
    let role = a11y::role(&a11y_c, &node.node.bus_name, &node.node.path).unwrap();
    let name = a11y::name(&a11y_c, &node.node.bus_name, &node.node.path).unwrap();
    eprintln!(
        "Text Editor: selection.select-all -> {} (role {role}, name {name:?}, depth {}), also_on {:?}; GTK FOCUSED {focused:?}",
        node.node, node.depth, loc.also_on
    );
    assert_eq!(
        role, 61,
        "the text view (role TEXT), not the title label (29)"
    );
    assert_eq!(
        focused,
        [(node.node.bus_name.clone(), node.node.path.clone())]
    );
    assert_eq!(snap.focus, Some(node.node.clone()));
    for name in ["clipboard.copy", "clipboard.paste"] {
        let on = snap.actions.get(name).map(|l| l.node);
        assert_eq!(on, Some(loc.node), "{name}: {:?}", snap.actions.keys());
    }
    let done = rt.block_on(c.activate(&w, "selection.select-all")).unwrap();
    assert_eq!(done.node, node.node);
    drop(c);
    drop(rt);
    h.shutdown().unwrap();
}
