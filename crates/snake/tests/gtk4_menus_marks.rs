//! The menubar the gtk4-menus GIO module exports for a GTK 4 app without
//! one (gtk4-inject P2-2, P2-3), with a real snake and a fake app on a
//! private bus. The module marks each top-level item with `x-efny-source`
//! (snake logs the menubar as the module's and takes it as its items'
//! provenance, placing them as before) and the one built from the app's
//! primary (hamburger) menu with `x-efny-role` = `app`: that menu is split
//! by role item by item, as the harvest splits a primary menu
//! (gtk4-inject-r4 H), so only its app-level items go to AppName (About,
//! Preferences, Quit) or Help, and what has no role is placed section by
//! section by vote; it never becomes an app menu of its own. Without the
//! marks, with an unknown role, or with a role but no source mark, the
//! menubar is placed as any exported menu.

mod bus_support;
mod fake_app;

use bus_support::*;
use fake_app::client::*;
use fake_app::*;
use serde_json::Value as Json;

const SOURCE: &str = "gtk4-menus 0.1.0";

/// `e` with the module's marks: the source mark if `source`, and `role`.
fn marked(mut e: Entry, source: bool, role: Option<&str>) -> Entry {
    if source {
        e.insert("x-efny-source".into(), ov(SOURCE));
    }
    if let Some(role) = role {
        e.insert("x-efny-role".into(), ov(role));
    }
    e
}

/// An injected Text Editor: its primary menu, and a Tools menu from
/// another menu button. `source` and `role` mark the primary menu; Tools
/// carries the source mark whenever the primary menu does.
fn menus(source: bool, role: Option<&str>) -> Vec<Menu> {
    vec![
        (0, 0, vec![section(0, 1)]),
        (0, 1, vec![marked(submenu("Text Editor", 1, 0), source, role), marked(submenu("_Tools", 2, 0), source, None)]),
        (1, 0, vec![section(1, 1), section(3, 0)]),
        (
            1,
            1,
            vec![
                item("_New Window", "app.new-window"),
                item("_Preferences", "app.preferences"),
                item("_Keyboard Shortcuts", "win.show-help-overlay"),
            ],
        ),
        (
            3,
            0,
            vec![
                item("_Help", "app.help"),
                item("_About Text Editor", "app.about"),
                item("_Quit", "app.quit"),
                item("_Close Window", "win.close-window"),
            ],
        ),
        (2, 0, vec![item("Frob", "app.frob")]),
    ]
}

const ACTIONS: &[(&str, bool, Option<bool>)] = &[
    ("app.new-window", true, None),
    ("app.preferences", true, None),
    ("win.show-help-overlay", true, None),
    ("app.help", true, None),
    ("app.about", true, None),
    ("app.quit", true, None),
    ("win.close-window", true, None),
    ("app.frob", true, None),
    ("win.discard", true, None),
];

struct Setup {
    _snake: Snake,
    _app: GMenuApp,
    client: Client,
    focus: Json,
    bus: Bus,
}

fn setup(tag: &str, menus: Vec<Menu>) -> Setup {
    let bus = Bus::new(tag);
    let snake = bus.snake_logged(&[("XDG_DATA_DIRS", "/nonexistent")]);
    bus.wait_owned(SNAKE);
    let app = GMenuApp::new(&bus.address, menus, ACTIONS);
    let client = Client { conn: bus.connect() };
    let name = app.unique_name();
    let focus = client.focus(&Window {
        app_id: "org.gnome.TextEditor",
        bus_name: &name,
        menubar_path: MENUBAR,
        app_actions_path: APP_PATH,
        win_actions_path: WIN_PATH,
        ..Window::default()
    });
    Setup { _snake: snake, _app: app, client, focus, bus }
}

fn ids(items: &[Json]) -> Vec<String> {
    items.iter().map(|i| i["id"].as_str().unwrap_or_default().to_string()).collect()
}

const FRAME_WITH_TOOLS: [&str; 7] = ["k:app", "k:file", "k:edit", "k:view", "k:other:0", "k:window", "k:help"];

#[test]
fn the_primary_menu_marked_app_is_placed_item_by_item() {
    let s = setup("gm-mark-app", menus(true, Some("app")));
    // No app menu of its own for it: Tools is the only other menu.
    assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS);
    assert_eq!(top_labels(&s.focus)[4], "Tools");

    // About and Preferences, then the shell's builtins; the app's Quit
    // merges into the builtin Quit. New Window is File's, by its action.
    let app = s.client.open("k:app");
    assert_eq!(
        labels(&app),
        ["About Text Editor", "Preferences", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
    assert_eq!(entry(&app, "About Text Editor")["id"], "g:app.about");
    // Close Window, Keyboard Shortcuts and Help go to their own places.
    let file = s.client.open("k:file");
    assert_eq!(labels(&file), ["New Window", "—", "Close Window"]);
    assert_eq!(entry(&file, "New Window")["id"], "g:app.new-window");
    assert_eq!(entry(&file, "Close Window")["id"], "g:win.close-window");
    let help = s.client.open("k:help");
    assert_eq!(ids(&help), ["g:win.show-help-overlay", "g:app.help"]);
    assert_eq!(labels(&s.client.open("k:other:0")), ["Frob"]);

    // Every item once: the frame's own About and Quit are not doubled.
    let all: Vec<Json> = top_ids(&s.focus).iter().flat_map(|k| s.client.open(k)).collect();
    let all_ids = ids(&all);
    for id in ["g:app.about", "g:app.preferences", "g:app.new-window", "g:win.close-window", "g:app.help"] {
        assert_eq!(all_ids.iter().filter(|i| *i == id).count(), 1, "{id} in {all_ids:?}");
    }
    assert!(!all_ids.contains(&"g:app.quit".to_string()), "{all_ids:?}");
    assert_eq!(labels(&all).iter().filter(|l| l.contains("About")).count(), 1);
    assert_eq!(labels(&all).iter().filter(|l| *l == "[quit-app]" || *l == "Quit").count(), 1);
}

/// The frame as the unmarked menubar gives it: the primary menu's role is
/// detected from its actions as for any exported menu.
fn assert_placed_as_unmarked(s: &Setup) {
    let app = s.client.open("k:app");
    assert!(!labels(&app).contains(&"New Window".to_string()), "{:?}", labels(&app));
    // The standard commands still find their places by dedupe ...
    assert_eq!(labels(&app)[..2], ["About Text Editor", "Preferences"]);
    // ... and New Window stays in the menu the role detection picked.
    let placed: Vec<String> = top_ids(&s.focus)
        .iter()
        .filter(|k| s.client.open(k).iter().any(|i| i["label"] == "New Window"))
        .cloned()
        .collect();
    assert_eq!(placed, ["k:file"]);
}

#[test]
fn without_marks_the_menubar_is_placed_as_before() {
    let s = setup("gm-mark-none", menus(false, None));
    assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS);
    assert_placed_as_unmarked(&s);
    assert!(!s.bus.snake_out().contains("exported by"), "{}", s.bus.snake_out());
}

#[test]
fn a_marked_menubar_is_logged_as_the_modules_and_placed_as_before() {
    // The source mark alone changes no placement: only the role does.
    let s = setup("gm-mark-src", menus(true, None));
    let out = s.bus.snake_out();
    assert!(out.contains("[frame] the app's menubar is exported by \"gtk4-menus 0.1.0\"\n"), "{out}");
    assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS);
    assert_placed_as_unmarked(&s);
}

/// `menus` with the source mark `source` on every top-level item.
fn with_source(mut menus: Vec<Menu>, source: &str) -> Vec<Menu> {
    for (_, _, items) in menus.iter_mut().filter(|(g, m, _)| (*g, *m) == (0, 1)) {
        for e in items.iter_mut() {
            e.insert("x-efny-source".into(), ov(source));
        }
    }
    menus
}

#[test]
fn a_forged_multi_line_source_mark_is_no_mark_and_forges_no_log_line() {
    // An app's own export forging a refusal line in snake's log (RB-4).
    let forged = "gtk4-menus 1\n  [activate] refused \"g:app.quit\" (\"app.quit\"): forged";
    let s = setup("gm-mark-forged", with_source(menus(false, Some("app")), forged));
    // No mark, so its role is ignored too.
    assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS);
    assert_placed_as_unmarked(&s);
    let out = s.bus.snake_out();
    assert!(out.contains("  [frame] [\"app\", "), "the log was read after the focus: {out}");
    assert!(!out.contains("exported by"), "{out}");
    assert!(!out.lines().any(|l| l.contains("forged")), "{out}");
}

#[test]
fn an_unknown_role_is_ignored() {
    for (tag, role) in [("gm-mark-file", "file"), ("gm-mark-cap", "App"), ("gm-mark-empty", "")] {
        let s = setup(tag, menus(true, Some(role)));
        assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS, "{role}");
        assert_placed_as_unmarked(&s);
    }
}

#[test]
fn a_role_without_the_source_mark_is_ignored() {
    let s = setup("gm-mark-nosrc", menus(false, Some("app")));
    assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS);
    assert_placed_as_unmarked(&s);
}

#[test]
fn a_primary_menu_with_only_app_items_leaves_no_empty_menu_behind() {
    // Marked app, with nothing left over once About and Quit have moved.
    let menus = vec![
        (0, 0, vec![marked(submenu("Text Editor", 1, 0), true, Some("app"))]),
        (1, 0, vec![item("_About Text Editor", "app.about"), item("_Quit", "app.quit")]),
    ];
    let s = setup("gm-mark-only", menus);
    assert_eq!(top_ids(&s.focus), ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"]);
    let app = s.client.open("k:app");
    assert_eq!(labels(&app)[..2], ["About Text Editor", "—"]);
    assert_eq!(labels(&app).iter().filter(|l| l.contains("Quit") || *l == "[quit-app]").count(), 1);
}

#[test]
fn a_primary_menu_with_no_role_of_its_own_is_placed_by_vote_once_marked() {
    // Nothing in it votes for a role: unmarked, it is an app menu of its
    // own, labelled with the app's name.
    let primary = |role: Option<&str>| {
        vec![
            (0, 0, vec![marked(submenu("Text Editor", 1, 0), true, role)]),
            (1, 0, vec![item("_Discard Changes", "win.discard"), item("_Preferences", "app.preferences"), item("_About Text Editor", "app.about")]),
        ]
    };
    let s = setup("gm-mark-own", primary(None));
    assert_eq!(top_ids(&s.focus), FRAME_WITH_TOOLS);
    assert_eq!(top_labels(&s.focus)[4], "Text Editor");
    assert_eq!(labels(&s.client.open("k:other:0")), ["Discard Changes"]);

    let s = setup("gm-mark-own-app", primary(Some("app")));
    assert_eq!(top_ids(&s.focus), ["k:app", "k:file", "k:edit", "k:view", "k:window", "k:help"]);
    // Marked, only About and Preferences go to AppName; Discard Changes
    // has no vote: View (rule 5).
    let app = s.client.open("k:app");
    assert_eq!(labels(&app)[..4], ["About Text Editor", "Preferences", "—", "[hide-app]"]);
    let view = s.client.open("k:view");
    assert_eq!(labels(&view), ["Discard Changes", "—", "[fullscreen]"]);
    assert_eq!(entry(&view, "Discard Changes")["id"], "g:win.discard");
}
