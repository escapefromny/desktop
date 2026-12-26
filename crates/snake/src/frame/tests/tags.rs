//! Role tags (M1): a tagged top-level menu goes where its tag says,
//! whatever its label or its actions suggest; untagged menus are still
//! detected.

use super::*;
use super::no_loss::assert_nothing_lost;
use crate::menu::MenuRole;

fn tagged(label: &str, role: MenuRole, children: Vec<Item>) -> Item {
    menu(label, children).with_role(role)
}

#[test]
fn a_tag_overrides_the_label() {
    let f = frame(vec![
        tagged("Datei", MenuRole::File, vec![keys("Exportieren", "<Primary>e")]),
        tagged("Edit", MenuRole::Own, vec![keys("Frob", "F5")]),
        tagged("Fenster", MenuRole::Window, vec![keys("Kacheln", "F6")]),
        tagged("Hilfe", MenuRole::Help, vec![keys("Handbuch", "F7")]),
        tagged("Ansicht", MenuRole::View, vec![keys("Lupe", "F8")]),
        tagged("Bearbeiten", MenuRole::Edit, vec![keys("Suchen", "<Primary>f")]),
    ]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    // Merged menus keep the frame's names (K1-3); an Own menu keeps its label
    // even when it reads like a frame menu.
    assert_eq!(f.menus[4].label, "Edit");
    assert_eq!(labels(&f, "file"), ["Exportieren", "—", "Close Window"]);
    assert_eq!(labels(&f, "edit").last().unwrap(), "Suchen");
    assert_eq!(labels(&f, "view"), ["Lupe", "—", "[fullscreen]"]);
    assert_eq!(labels(&f, "other:0"), ["Frob"]);
    assert_eq!(labels(&f, "window"), ["[window-management]", "—", "Kacheln"]);
    assert_eq!(labels(&f, "help").last().unwrap(), "Handbuch");
}

#[test]
fn a_tag_overrides_the_actions_inside() {
    // Every action votes Edit; the tag says View.
    let f = frame(vec![tagged("Stuff", MenuRole::View, vec![gm("Find", "win.find"), gm("Replace", "win.replace")])]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(labels(&f, "view"), ["Find", "Replace", "—", "[fullscreen]"]);
}

#[test]
fn an_app_tagged_menu_goes_to_appname() {
    let f = frame(vec![
        tagged("", MenuRole::App, vec![keys("Settings Sync", "F9"), gm("About Foo", "app.about"), keys("Licenses", "F10")]),
        tagged("Tools", MenuRole::Own, vec![keys("Run", "F5")]),
    ]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    assert_eq!(
        labels(&f, "app"),
        ["About Foo", "—", "Settings Sync", "Licenses", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
}

#[test]
fn an_app_tagged_menus_items_are_set_apart_from_loose_items() {
    // M1-5: a separator on each side of the App menu's items, between them
    // and the source's loose top-level items before and after.
    let f = frame(vec![
        keys("Before", "F3"),
        tagged("", MenuRole::App, vec![keys("Sync", "F9"), keys("Licenses", "F10")]),
        keys("After", "F4"),
    ]);
    assert_eq!(
        labels(&f, "app"),
        ["Before", "—", "Sync", "Licenses", "—", "After", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
}

#[test]
fn standard_commands_in_any_tagged_menu_land_in_their_places() {
    let f = frame(vec![tagged(
        "Misc",
        MenuRole::Own,
        vec![
            Item::item("Leave").with_source(Source::GtkAction { name: "app.quit".into(), target: None }),
            keys("Frob", "F5"),
        ],
    )]);
    // app.quit, whatever its label, merges into the builtin Quit (R3-3).
    assert_eq!(labels(&f, "app").last().unwrap(), "[quit-app]");
    assert!(!everywhere(&f).iter().any(|(_, l)| l == "Leave"));
    assert_eq!(labels(&f, "other:0"), ["Frob"]);
}

#[test]
fn untagged_menus_are_still_detected() {
    let f = frame(vec![menu("Edit", vec![keys("Find", "<Primary>f")]), menu("Tools", vec![keys("Run", "F5")])]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    assert_eq!(labels(&f, "edit").last().unwrap(), "Find");
}

#[test]
fn tagged_curated_menus_and_l1_layout_menus_combine() {
    // M1-1: tags, detection among the app's menus and L1's label roles in
    // one frame. App-tagged menus never count among the app's menus, and
    // L1's menus never count either (L1-1); the File- and View-tagged menus
    // do, so "Stuff" is the 3rd of 3: its File/Help tie goes to Help. L1's
    // "View" menu keeps its label's role though its action votes Edit.
    let f = build(&FrameInput {
        app_name: "Foo".into(),
        menus: vec![
            tagged("", MenuRole::App, vec![keys("Licenses", "F10")]),
            tagged("Datei", MenuRole::File, vec![keys("Exportieren", "F2")]),
            tagged("Ansicht", MenuRole::View, vec![keys("Lupe", "F8")]),
            menu("Stuff", vec![gm("Export", "win.export"), gm("Report", "win.report-bug")]),
        ],
        layout: vec![menu("View", vec![gm("Find Things", "win.find")])],
        homepage: None,
        ..FrameInput::default()
    });
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(labels(&f, "app"), ["Licenses", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(labels(&f, "file"), ["Exportieren", "—", "Close Window"]);
    assert_eq!(labels(&f, "view"), ["Lupe", "—", "Find Things", "—", "[fullscreen]"]);
    assert_eq!(labels(&f, "help"), ["Help", "—", "Export", "Report"]);
}

#[test]
fn twins_in_differently_tagged_menus_lose_nothing() {
    // The M1a review's probe: every tag, a nested submenu in the App menu,
    // and the K1-7 twins (Close / Close Window on Ctrl+W, Fullscreen / Full
    // Screen on F11) split across tagged menus. Tags move menus; they never
    // cost an item.
    let menus = vec![
        tagged("", MenuRole::App, vec![keys("Settings", "F9"), menu("More", vec![keys("Licenses", "F10"), keys("Credits", "F12")])]),
        tagged("Datei", MenuRole::File, vec![keys("Close", "<Primary>w")]),
        tagged("Bearbeiten", MenuRole::Edit, vec![gm("Find", "win.find")]),
        tagged("Ansicht", MenuRole::View, vec![keys("Fullscreen", "F11")]),
        tagged("Extras", MenuRole::Own, vec![keys("Full Screen", "F11")]),
        tagged("Fenster", MenuRole::Window, vec![keys("Close Window", "<Primary>w")]),
        tagged("Hilfe", MenuRole::Help, vec![keys("Handbuch", "F7")]),
        menu("Tools", vec![keys("Run", "F5")]),
    ];
    let f = frame(menus.clone());
    assert_nothing_lost(&menus, &f);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "other:1", "window", "help"]);
    assert_eq!(labels(&f, "app")[..3], ["Settings", "More", "—"]);
    assert_eq!(labels(&f, "file"), ["Close"]);
    assert_eq!(labels(&f, "edit").last().unwrap(), "Find");
    assert_eq!(labels(&f, "view"), ["Fullscreen"]);
    assert_eq!(labels(&f, "other:0"), ["Full Screen"]);
    assert_eq!(labels(&f, "other:1"), ["Run"]);
    assert_eq!(labels(&f, "window"), ["[window-management]", "—", "Close Window"]);
    assert_eq!(labels(&f, "help").last().unwrap(), "Handbuch");
}
