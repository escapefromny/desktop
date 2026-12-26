//! R3-3: the frame's Quit is always the shell's `quit-app` builtin. The
//! app's own quit item, from any source, merges into it: never shown, and
//! no second Quit anywhere in the frame.

use super::*;
use crate::frame::Convention;
use crate::menu::MenuRole;

fn gtk(label: &str, action: &str) -> Item {
    Item::item(label).with_source(Source::GtkAction {
        name: action.into(),
        target: None,
    })
}

/// Every label in the frame, at any depth, "[name]" for builtins.
fn every(f: &Frame) -> Vec<String> {
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for i in items {
            out.push(show(i));
            walk(&i.children, out);
        }
    }
    let mut out = vec![];
    for m in &f.menus {
        walk(&m.items, &mut out);
    }
    out
}

/// The App menu ends with the builtin Quit, and the frame has exactly one
/// Quit: that builtin.
fn one_builtin_quit(f: &Frame) {
    let app = labels(f, "app");
    assert_eq!(app[app.len() - 2..], ["—", "[quit-app]"], "{app:?}");
    let quit = f.menu("k:app").unwrap().items.last().unwrap();
    assert_eq!((quit.label.as_str(), quit.sources.len()), ("Quit", 0));
    let all = every(f);
    assert_eq!(
        all.iter().filter(|l| *l == "[quit-app]").count(),
        1,
        "{all:?}"
    );
    assert!(
        !all.iter()
            .any(|l| crate::frame::keys::normalize_label(l) == "quit"),
        "{all:?}"
    );
    // The app's quit action is offered nowhere.
    for key in f.keys() {
        let ids: Vec<String> = f
            .render(&format!("k:{key}"), &Exported)
            .unwrap()
            .into_iter()
            .map(|mi| mi.action)
            .collect();
        assert!(!ids.iter().any(|a| a == "app.quit"), "{key}: {ids:?}");
    }
}

#[test]
fn without_an_app_quit_the_builtin() {
    one_builtin_quit(&frame(vec![]));
    one_builtin_quit(&frame(vec![menu("File", vec![gm("Save", "app.save")])]));
}

#[test]
fn an_exported_menus_quit_merges() {
    // GMenuModel, in a menu and loose, and dbusmenu by label.
    let f = frame(vec![
        gm("Quit", "app.quit"),
        menu(
            "File",
            vec![gm("Save", "app.save"), sep(), gm("_Quit", "app.quit")],
        ),
    ]);
    one_builtin_quit(&f);
    assert_eq!(labels(&f, "file"), ["Save", "—", "Close Window"]);
    let f = frame(vec![menu(
        "File",
        vec![dm("Open", 1), dm("Quit", 2).with_accel("Ctrl+Q")],
    )]);
    one_builtin_quit(&f);
    assert_eq!(labels(&f, "file")[0], "Open");
}

#[test]
fn a_curated_quit_merges_whatever_runs_it() {
    // A curated keystroke Quit (Electron menus), and a curated item naming
    // the exported action, in tagged menus.
    let f = frame(vec![
        menu(
            "File",
            vec![keys("New Window", "<Primary>n"), keys("Quit", "<Primary>q")],
        )
        .with_role(MenuRole::File),
        menu("Tools", vec![gtk("Exit", "app.quit"), keys("Frob", "F5")]).with_role(MenuRole::Own),
    ]);
    one_builtin_quit(&f);
    assert!(!every(&f).iter().any(|l| l == "Exit"));
    assert_eq!(labels(&f, "other:0"), ["Frob"]);
    // A curated App-tagged menu's Quit too.
    let f = frame(vec![menu(
        "App",
        vec![keys("Licenses", "F9"), keys("Quit", "<Primary>q")],
    )
    .with_role(MenuRole::App)]);
    one_builtin_quit(&f);
    assert!(labels(&f, "app").contains(&"Licenses".to_string()));
}

#[test]
fn a_harvested_primary_menus_quit_merges() {
    // As step 4 gives it (resolve::split): the AppName-tagged leftovers.
    let f = frame(vec![
        menu("File", vec![gtk("New Window", "app.new-window")]).with_role(MenuRole::File),
        menu(
            "Foo",
            vec![gtk("Donate", "app.donate"), gtk("Quit", "app.quit")],
        )
        .with_role(MenuRole::App),
    ]);
    one_builtin_quit(&f);
    assert!(labels(&f, "app").contains(&"Donate".to_string()));
}

#[test]
fn every_quit_like_item_that_would_read_quit_merges() {
    // The action's winner, a second item labelled just Quit with another
    // action, and one naming the quit action under another label.
    let f = frame(vec![
        menu("File", vec![gm("Quit", "app.quit")]),
        menu(
            "Edit",
            vec![
                gm("Quit", "win.quit-all"),
                gm("Leave", "app.quit"),
                gm("Find", "win.find"),
            ],
        ),
    ]);
    one_builtin_quit(&f);
    assert!(!every(&f).iter().any(|l| l == "Leave"));
    assert_eq!(labels(&f, "edit").last().unwrap(), "Find");
}

#[test]
fn a_different_command_that_starts_with_quit_stays() {
    // K1-1 still holds for a command of its own.
    let f = frame(vec![
        menu("File", vec![gm("Quit", "app.quit")]),
        menu(
            "Edit",
            vec![dm("Quit Everything", 4).with_accel("Ctrl+Shift+Q")],
        ),
    ]);
    assert_eq!(labels(&f, "app").last().unwrap(), "[quit-app]");
    assert!(labels(&f, "edit").contains(&"Quit Everything".to_string()));
}

#[test]
fn an_unknown_apps_quit_merges_too() {
    let f = build(&FrameInput {
        app_name: "Warp".into(),
        menus: vec![menu("File", vec![dm("Quit", 7)])],
        convention: Convention::Unknown,
        ..FrameInput::default()
    });
    one_builtin_quit(&f);
}
