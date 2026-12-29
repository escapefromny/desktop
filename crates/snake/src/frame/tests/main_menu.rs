//! A menu button titled only by what such a button is called ("Main
//! Menu") is an app's whole menu folded into one, not a menu of that name:
//! its sections are placed one by one, as an untitled menu's are. Modelled
//! on Hylki's, as the gtk4-menus module exports it: its one menu button
//! has the tooltip "Main Menu", is not `primary` and has an icon of its own.

use super::*;
use crate::frame::untitled::is_untitled;
use crate::menu::MenuRole;

fn win(label: &str, name: &str) -> Item {
    gm(label, &format!("win.efny.win.{name}"))
}

fn hylki() -> Item {
    menu(
        "Main Menu",
        vec![
            win("Undo", "undo").with_accel("<Primary>z"),
            win("Redo", "redo").with_accel("<Primary><Shift>z"),
            sep(),
            win("Settings", "accounts"),
            // Served when it opens: nothing in it is known yet.
            menu("Layout", vec![]),
            sep(),
            win("Open Message File…", "open-message-file"),
            win("Import Mail…", "import-mail"),
            win("Print Preview…", "print-preview"),
            win("Print Message…", "print"),
            sep(),
            win("Show Status Bar", "status-bar"),
            win("Keyboard Shortcuts", "shortcuts"),
            win("Check for Updates…", "updates"),
            win("About Hylki", "about"),
            sep(),
            gm("Quit", "app.quit"),
        ],
    )
}

#[test]
fn a_main_menu_is_placed_section_by_section() {
    let f = frame(vec![hylki()]);
    assert_eq!(labels(&f, "app")[..4], ["About Hylki", "Check for Updates…", "Settings", "—"]);
    assert_eq!(
        labels(&f, "file"),
        ["Open Message File…", "Import Mail…", "Print Preview…", "Print Message…", "—", "Close Window"]
    );
    assert_eq!(labels(&f, "view"), ["Layout", "—", "Show Status Bar", "—", "[fullscreen]"]);
    assert_eq!(labels(&f, "help")[0], "Keyboard Shortcuts");
    assert_eq!(find(&f, "app", "Settings").action_name(), Some("win.efny.win.accounts"));
    assert!(!f.menus.iter().any(|m| m.label == "Main Menu"));
}

#[test]
fn what_a_menu_button_is_called_is_no_title() {
    for label in ["Main Menu", "_Main Menu", "main menu", "Menu", "Primary Menu", "Application Menu"] {
        assert!(is_untitled(&menu(label, vec![]), "Foo"), "{label:?}");
    }
    for label in ["Main", "Menus", "View Menu", "Document Menu"] {
        assert!(!is_untitled(&menu(label, vec![]), "Foo"), "{label:?}");
    }
    // Somebody chose it.
    assert!(!is_untitled(&menu("Menu", vec![]).with_role(MenuRole::Own), "Foo"));
}

#[test]
fn updates_go_under_about_from_any_menu() {
    for item in [dm("Check for _Updates...", 3), gm("Look for News", "app.check-for-updates")] {
        let label = item.label.clone();
        let f = frame(vec![menu("Help", vec![gm("About", "app.about"), item, dm("Release Notes", 4)])]);
        assert_eq!(labels(&f, "app")[..3], ["About".to_string(), label.clone(), "—".into()]);
        assert!(!labels(&f, "help").contains(&label));
    }
    // Another command that only begins the same.
    let f = frame(vec![menu("Help", vec![dm("Check for Updates Automatically", 3)])]);
    assert!(labels(&f, "help").contains(&"Check for Updates Automatically".to_string()));
}

#[test]
fn settings_and_preferences_are_both_kept() {
    let f = frame(vec![menu("Tools", vec![dm("Settings", 1), gm("Preferences", "app.preferences")])]);
    assert_eq!(labels(&f, "app")[0], "Preferences", "its action says so");
    assert_eq!(labels(&f, "other:0"), ["Settings"]);
}
