//! L1's output through the frame (K1): every item lands in its role's
//! menu, collapses with the baselines it stands for, and never repeats an
//! item of the app's own menu.

use super::*;
use crate::frame::{build, Frame, FrameInput};
use crate::layout::table::TABLE;
use crate::menu::Kind;

/// The frame for the app's own menus and L1's.
fn framed(i: &LayoutInput) -> Frame {
    build(&FrameInput {
        app_name: "App".into(),
        menus: i.placed.clone(),
        layout: place(i),
        homepage: None,
        ..FrameInput::default()
    })
}

fn labels(f: &Frame, key: &str) -> Vec<String> {
    let m = f.menu(&format!("k:{key}")).unwrap_or_else(|| panic!("no {key}: {:?}", f.keys()));
    m.items
        .iter()
        .map(|i| match &i.kind {
            Kind::Separator => "—".into(),
            Kind::Builtin(b) => format!("[{b}]"),
            _ => i.label.clone(),
        })
        .collect()
}

fn find<'a>(f: &'a Frame, key: &str, label: &str) -> &'a Item {
    let m = f.menu(&format!("k:{key}")).unwrap();
    m.items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no {label} in {key}"))
}

/// Every leaf label appears once in the whole frame.
fn assert_no_duplicates(f: &Frame) {
    let mut seen: Vec<String> = vec![];
    for m in &f.menus {
        for i in m.items.iter().filter(|i| i.is_leaf()) {
            let l = crate::frame::keys::normalize_label(&i.label);
            assert!(!seen.contains(&l), "{} twice in {:?}", i.label, f.keys());
            seen.push(l);
        }
    }
}

/// Text Editor's own primary menu (editor-window.ui), as H1 harvests it.
fn text_editor_menu() -> Item {
    let a = |label: &str, action: &str| Item::item(label).with_source(atspi(action)).with_provenance("harvest");
    Item::submenu(
        "Text Editor",
        vec![
            a("_New Window", "app.new-window"), a("_Save", "page.save"), a("Save _As…", "page.save-as"),
            a("_Discard Changes…", "page.discard-changes"), a("_Find/Replace…", "page.begin-search"),
            a("_Print…", "page.print"), a("Fullscreen", "win.fullscreen"), a("Leave Fullscreen", "win.unfullscreen"),
            a("P_references", "win.show-preferences"), a("_Keyboard Shortcuts", "app.shortcuts"),
            a("A_bout Text Editor", "app.about"),
        ],
    )
}

#[test]
fn text_editor_alone_fills_the_frame_without_duplicates() {
    let f = framed(&text_editor());
    assert_no_duplicates(&f);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(
        labels(&f, "file"),
        ["New Document", "New Window", "Open…", "Save", "Save As…", "Print…", "Close Tab", "—", "Close Window"]
    );
    assert_eq!(
        labels(&f, "edit"),
        [
            "Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find…", "Find and Replace…",
            "Emoji & Symbols",
        ]
    );
    assert_eq!(labels(&f, "view"), ["Zoom In", "Zoom Out", "Actual Size", "—", "Fullscreen"]);
    assert_eq!(
        labels(&f, "window"),
        [
            "[window-management]", "—", "Next Tab", "Previous Tab", "Move Tab Left", "Move Tab Right",
            "Move Tab to New Window",
        ]
    );
    // Text Editor lists no shortcuts action: no Keyboard Shortcuts (R2-2).
    assert_eq!(labels(&f, "help"), ["Help"]);
    assert_eq!(labels(&f, "app")[0], "Preferences");
    // L1's items took the baselines' places, keeping the baseline keystroke.
    assert_eq!(find(&f, "edit", "Undo").sources, vec![atspi("text.undo"), keys("<Primary>z")]);
    assert_eq!(find(&f, "edit", "Copy").sources, vec![keys("<Primary>c"), atspi("clipboard.copy")]);
    // Ctrl+W is Text Editor's Close Tab (its Close Document): shown and
    // run there, and not on Close Window (L1-2).
    assert_eq!(find(&f, "file", "Close Window").sources, vec![atspi("window.close")]);
    assert_eq!(find(&f, "file", "Close Window").accel, "");
    assert_eq!(find(&f, "file", "Close Tab").accel, "<Primary>w");
    assert_eq!(find(&f, "view", "Fullscreen").sources, vec![atspi("win.toggle-fullscreen"), keys("F11")]);
}

#[test]
fn text_editor_with_its_own_menu_adds_only_what_the_menu_lacks() {
    let mut te = text_editor();
    te.placed = vec![text_editor_menu()];
    let added: Vec<String> = place(&te).into_iter().flat_map(|m| m.children).map(|i| i.label).collect();
    assert_eq!(
        added,
        strs(&[
            "New Document", "Open…", "Close Tab", "Close Window", "Undo", "Redo", "Cut", "Copy", "Paste",
            "Select All", "Find and Replace…", "Emoji & Symbols", "Zoom In", "Zoom Out", "Actual Size",
            "Next Tab", "Previous Tab", "Move Tab Left", "Move Tab Right", "Move Tab to New Window", "Help",
        ])
    );
    let f = framed(&te);
    assert_no_duplicates(&f);
    // The app's own items win: its Fullscreen, Find/Replace and Shortcuts.
    assert_eq!(find(&f, "view", "Fullscreen").sources[0], atspi("win.fullscreen"));
    assert_eq!(find(&f, "help", "_Keyboard Shortcuts").sources[0], atspi("app.shortcuts"));
    assert!(labels(&f, "file").contains(&"_Find/Replace…".to_string()));
    // Its destructive item is there because its own menu put it there.
    assert!(labels(&f, "file").contains(&"_Discard Changes…".to_string()));
}

#[test]
fn destructive_actions_reach_the_frame_only_through_the_apps_menu() {
    let kill = Item::item("Kill").with_source(atspi("app.kill"));
    let mut actions = listed(fixtures::DESTRUCTIVE);
    actions.extend(listed(&["page.save"]));
    let without = input(actions.clone(), vec![], vec![]);
    let with = input(actions, vec![], vec![Item::submenu("Process", vec![kill])]);
    let names = |f: &Frame| -> Vec<String> {
        f.menus.iter().flat_map(|m| m.items.iter()).filter_map(|i| i.action_name().map(String::from)).collect()
    };
    assert_eq!(names(&framed(&without)), ["page.save"]);
    let f = framed(&with);
    assert!(names(&f).contains(&"app.kill".to_string()));
    assert_eq!(names(&f).iter().filter(|n| fixtures::DESTRUCTIVE.contains(&n.as_str())).count(), 1);
}

#[test]
fn every_table_command_lands_in_its_roles_frame_menu() {
    // One action per entry, so every entry is placed; About and
    // Preferences go to AppName as the frame always does.
    let names: Vec<String> = TABLE.iter().map(|e| e.actions[0].replace("*.", "win.")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let all = input(listed(&refs), vec![], vec![]);
    assert_eq!(place(&all).iter().map(|m| m.children.len()).sum::<usize>(), TABLE.len());
    let f = framed(&all);
    assert_no_duplicates(&f);
    for entry in TABLE {
        let key = match entry.label {
            "About" | "Preferences" => "app",
            _ => entry.role.key(),
        };
        let menu = labels(&f, key);
        assert!(menu.contains(&entry.label.to_string()), "{} not in {key}: {menu:?}", entry.label);
    }
}

#[test]
fn loupe_and_papers_frames_have_no_duplicates() {
    for i in [loupe(false), loupe(true), papers(false), papers(true)] {
        let f = framed(&i);
        assert_no_duplicates(&f);
        assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    }
    let f = framed(&loupe(false));
    assert_eq!(labels(&f, "app")[0], "About");
    assert_eq!(labels(&f, "file"), ["Open…", "Save As…", "—", "Close Window"]);
}

/// L1-1: L1's menus do not count when the frame detects the roles of the
/// app's own menus. "Misc" ties Window and Help; as the last of the app's
/// two menus it is Help, however many menus L1 adds.
#[test]
fn l1_menus_leave_the_roles_of_the_apps_menus_alone() {
    let a = |label: &str, action: &str| Item::item(label).with_source(atspi(action));
    let mut te = text_editor();
    te.placed = vec![
        Item::submenu("Stuff", vec![a("Frob", "win.frob")]),
        Item::submenu("Misc", vec![a("Shrink", "win.minimize"), a("Contents", "win.contents")]),
    ];
    assert!(place(&te).len() >= 4, "L1 adds several menus: {:?}", layout(&te));
    let f = framed(&te);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    assert_eq!(labels(&f, "help")[1..], ["—", "Shrink", "Contents"]);
    assert!(!labels(&f, "window").contains(&"Shrink".to_string()));
    // L1's own Window items still merge into Window by their menu's label.
    assert!(labels(&f, "window").contains(&"Next Tab".to_string()));
}

/// L1-3: with no fullscreen action listed, View keeps the builtin
/// Fullscreen rather than a keystroke-only item from a shortcut title.
#[test]
fn a_keystroke_only_fullscreen_never_replaces_the_builtin() {
    let f = framed(&loupe(false));
    assert_eq!(labels(&f, "view"), ["Zoom In", "Zoom Out", "Actual Size", "—", "[fullscreen]"]);
    let titled = input(vec![], accel_shortcuts(&[("Toggle Fullscreen", "F11")]), vec![]);
    assert!(place(&titled).is_empty(), "{:?}", layout(&titled));
    // With the action listed, the app's own toggle takes the place.
    let f = framed(&papers(false));
    assert_eq!(find(&f, "view", "Fullscreen").sources, vec![atspi("win.fullscreen"), keys("F11")]);
}
