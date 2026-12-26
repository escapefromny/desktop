//! Role merging: by the actions inside first, then by English label.

use super::*;
use crate::frame::roles::{action_role, detect, label_role, Role};

#[test]
fn a_menu_merges_by_its_actions_whatever_its_label_and_file_keeps_its_name() {
    let f = frame(vec![menu("Stuff", vec![gm("Save", "app.save"), gm("Open", "win.open")])]);
    assert_eq!(labels(&f, "file"), ["Save", "Open", "—", "Close Window"]);
    assert_eq!(f.menu("k:file").unwrap().label, "File");
}

#[test]
fn a_tabs_menu_merges_into_window_which_stays_window() {
    let f = frame(vec![
        menu("File", vec![gm("New Tab", "win.new-tab")]),
        menu("Tabs", vec![gm("Next Tab", "win.next-tab"), gm("Previous Tab", "win.previous-tab"), gm("Detach Tab", "win.detach-tab")]),
        menu("Help", vec![gm("Manual", "app.help")]),
    ]);
    let top: Vec<&str> = f.menus.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(top, ["Foo", "File", "Edit", "View", "Window", "Help"]);
    assert_eq!(labels(&f, "window"), ["[window-management]", "—", "Next Tab", "Previous Tab", "Detach Tab"]);
}

#[test]
fn a_german_file_menu_merges_into_file_by_its_actions() {
    let f = frame(vec![menu("_Datei", vec![gm("Speichern", "app.save"), gm("Öffnen", "win.open")])]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(labels(&f, "file"), ["Speichern", "Öffnen", "—", "Close Window"]);
    // The bar's names are English for now (design.md, K1-3).
    assert_eq!(f.menu("k:file").unwrap().label, "File");
}

#[test]
fn a_non_english_menu_with_no_known_actions_stays_an_app_menu() {
    let f = frame(vec![
        menu("_Datei", vec![gm("Speichern", "app.save")]),
        menu("_Lesezeichen", vec![gm("Hinzufügen", "win.bookmark-add")]),
    ]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    assert_eq!(f.menu("k:other:0").unwrap().label, "Lesezeichen");
    assert_eq!(labels(&f, "other:0"), ["Hinzufügen"]);
}

#[test]
fn a_menu_with_no_known_actions_merges_by_its_english_label() {
    let f = frame(vec![
        menu("_Edit", vec![gm("Frobnicate", "app.frobnicate")]),
        menu("Help ", vec![dm("Manual", 3)]),
        menu("Window", vec![keys("Tile", "<Super>t")]),
    ]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Frobnicate"]);
    assert_eq!(labels(&f, "help"), ["Help", "—", "Manual"]);
    assert_eq!(labels(&f, "window"), ["[window-management]", "—", "Tile"]);
}

#[test]
fn actions_win_over_the_label() {
    let m = menu("_View", vec![gm("Save", "app.save"), gm("Print", "win.print"), gm("Zoom", "win.zoom-in")]);
    assert_eq!(detect(&m, 2, 4), Some(Role::File));
}

#[test]
fn the_majority_of_actions_decides() {
    let m = menu("x", vec![gm("Find", "win.find"), gm("Replace", "win.replace"), gm("Zoom In", "win.zoom-in")]);
    assert_eq!(detect(&m, 2, 4), Some(Role::Edit));
}

#[test]
fn a_tie_goes_to_the_role_whose_usual_place_is_nearest() {
    let m = menu("x", vec![gm("Save", "app.save"), gm("Find", "win.find")]);
    assert_eq!(detect(&m, 0, 4), Some(Role::File));
    assert_eq!(detect(&m, 1, 4), Some(Role::Edit));
    let h = menu("x", vec![gm("Help", "app.help"), gm("Next Tab", "win.next-tab")]);
    assert_eq!(detect(&h, 3, 4), Some(Role::Help));
    assert_eq!(detect(&h, 2, 4), Some(Role::Window));
}

#[test]
fn nested_submenus_and_separators_do_not_vote() {
    let m = menu("Tools", vec![sep(), menu("Save", vec![gm("Save", "app.save")])]);
    assert_eq!(detect(&m, 0, 1), None);
}

#[test]
fn action_roles_use_the_last_segment() {
    assert_eq!(action_role("app.save"), Some(Role::File));
    assert_eq!(action_role("win.select-all"), Some(Role::Edit));
    assert_eq!(action_role("view.zoom-in"), Some(Role::View));
    assert_eq!(action_role("win.next-tab"), Some(Role::Window));
    assert_eq!(action_role("win.show-help-overlay"), Some(Role::Help));
    assert_eq!(action_role("app.about"), None);
    assert_eq!(action_role("app.quit"), None);
    assert_eq!(action_role("unknown"), None);
}

#[test]
fn label_roles_strip_mnemonics_and_case_and_know_only_english() {
    assert_eq!(label_role("_File"), Some(Role::File));
    assert_eq!(label_role("  EDIT "), Some(Role::Edit));
    assert_eq!(label_role("_View"), Some(Role::View));
    assert_eq!(label_role("Window"), Some(Role::Window));
    assert_eq!(label_role("_Help"), Some(Role::Help));
    assert_eq!(label_role("_Datei"), None);
    assert_eq!(label_role("Files"), None);
    assert_eq!(label_role(""), None);
}

#[test]
fn several_menus_with_one_role_merge_in_order_with_a_separator() {
    let f = frame(vec![
        menu("File", vec![gm("New", "app.new")]),
        menu("Document", vec![gm("Print", "win.print")]),
    ]);
    assert_eq!(labels(&f, "file"), ["New", "—", "Print", "—", "Close Window"]);
}
