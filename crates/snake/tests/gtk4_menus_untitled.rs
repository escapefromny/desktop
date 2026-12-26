//! The untitled menu the gtk4-menus GIO module exports (gtk4-inject-r2 F1)
//! reaching snake's frame (F2), end to end: a real snake and a fake app on
//! a private bus. The module exports a menu it found no title for as a
//! top-level submenu item with no `label` attribute, marked `x-efny-role`
//! = `untitled` beside its source mark (Papers' document menu, from a
//! header-bar button that is not its primary menu). Snake keeps such an
//! item with an empty label, so the frame places each of its sections by
//! vote instead of making it a menu of the bar. A leaf with no label is
//! still dropped, at the top level and inside a menu.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::busy::BARE;
use fake_app::client::*;
use fake_app::*;
use serde_json::Value as Json;

const SOURCE: &str = "gtk4-menus 0.1.0";
const PRIMARY: &str = "Document Viewer";

/// `e` with the module's source mark and `role`.
fn marked(mut e: Entry, role: Option<&str>) -> Entry {
    e.insert("x-efny-source".into(), ov(SOURCE));
    if let Some(role) = role {
        e.insert("x-efny-role".into(), ov(role));
    }
    e
}

/// What the module exports for a submenu with no title: no `label`.
fn untitled(group: u32, menu: u32) -> Entry {
    let mut e = submenu("", group, menu);
    e.remove("label");
    marked(e, Some("untitled"))
}

/// An item with no `label` (a leaf: nothing to show).
fn unlabelled(action: &str) -> Entry {
    let mut e = item("", action);
    e.remove("label");
    e
}

/// An injected Papers: its primary menu marked `app`, and its document
/// menu, untitled, with three sections that have no role of their own.
/// `extra` is added to the top level.
fn papers(extra: Vec<Entry>) -> Vec<Menu> {
    let mut top = vec![marked(submenu(PRIMARY, 1, 0), Some("app")), untitled(2, 0)];
    top.extend(extra);
    vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, top),
        (1, 0, vec![item("_About Document Viewer", "app.about")]),
        (2, 0, vec![section(2, 1), section(2, 2), section(2, 3)]),
        (2, 1, vec![item("Sign Digitally…", "win.digital-signing"), unlabelled("win.frob")]),
        (
            2,
            2,
            vec![
                item("Continuous", "win.continuous"),
                item("Dual", "win.dual-page"),
                item("Odd Pages Left", "win.dual-odd-left"),
                item("Right to Left Document", "win.rtl"),
            ],
        ),
        (2, 3, vec![item("Document Properties", "win.show-properties")]),
    ]
}

const ACTIONS: &[(&str, bool, Option<bool>)] = &[
    ("app.about", true, None),
    ("win.digital-signing", true, None),
    ("win.continuous", true, Some(true)),
    ("win.dual-page", true, Some(false)),
    ("win.dual-odd-left", true, Some(false)),
    ("win.rtl", true, Some(false)),
    ("win.show-properties", true, None),
    ("win.frob", true, None),
];

struct Setup {
    _snake: Snake,
    _app: GMenuApp,
    client: Client,
    focus: Json,
    _bus: Bus,
}

fn setup(tag: &str, menus: Vec<Menu>) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake_logged(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = GMenuApp::new(&bus.address, menus, ACTIONS);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    let focus = client.focus(&Window {
        app_id: "org.gnome.Papers",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
    Setup { _snake: snake, _app: app, client, focus, _bus: bus }
}

/// Every item of the bar, menu by menu.
fn all(s: &Setup) -> Vec<Json> {
    top_ids(&s.focus).iter().flat_map(|k| s.client.open(k)).collect()
}

#[test]
fn an_unlabelled_untitled_menu_is_placed_section_by_section_by_vote() {
    let s = setup("gm-untitled", papers(vec![]));
    // No menu of the bar for it, and none named for the app.
    assert_eq!(top_ids(&s.focus), BARE);
    let tops = top_labels(&s.focus);
    assert!(tops[1..].iter().all(|l| !l.is_empty() && l != PRIMARY && l != "Papers"), "{tops:?}");

    // Its sections land by vote, each set apart: File, View, File.
    let file = s.client.open("k:file");
    assert_eq!(labels(&file), ["Sign Digitally…", "—", "Document Properties", "—", "Close Window"]);
    assert_eq!(entry(&file, "Sign Digitally…")["id"], "g:win.digital-signing");
    assert_eq!(entry(&file, "Document Properties")["id"], "g:win.show-properties");
    let view = s.client.open("k:view");
    assert_eq!(
        labels(&view)[..4],
        ["Continuous", "Dual", "Odd Pages Left", "Right to Left Document"]
    );
    assert_eq!(entry(&view, "Continuous")["id"], "g:win.continuous");
    // The marked primary menu's About goes to AppName.
    assert_eq!(labels(&s.client.open("k:app"))[0], "About Document Viewer");

    // Each placed once; the leaf with no label nowhere.
    let all = all(&s);
    for label in ["Sign Digitally…", "Continuous", "Dual", "Odd Pages Left", "Right to Left Document", "Document Properties"] {
        assert_eq!(labels(&all).iter().filter(|l| *l == label).count(), 1, "{label}");
    }
    assert!(all.iter().all(|i| i["id"] != "g:win.frob"), "{:?}", labels(&all));
}

#[test]
fn a_top_level_leaf_with_no_label_is_still_dropped() {
    let s = setup("gm-untitled-leaf", papers(vec![marked(unlabelled("win.frob"), None)]));
    assert_eq!(top_ids(&s.focus), BARE);
    let all = all(&s);
    assert!(all.iter().all(|i| i["id"] != "g:win.frob"), "{:?}", labels(&all));
}
