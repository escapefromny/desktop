//! gtk4-inject-r4 H: an app's primary (hamburger) menu is the app's
//! whole menu folded into one button, not a macOS app menu. Only its
//! app-level items go to AppName (About, Preferences, Quit) or Help
//! (Keyboard Shortcuts, Help); every other section is placed by vote, as
//! in any untitled menu. The same menu gives the same frame whether the
//! harvest read it (`primary` set on its button) or the gtk4-menus module
//! exported it (marked `x-efny-role` = `app`).
//!
//! Fixtures and builders: `primary_fixtures`.

use super::primary_fixtures::*;
use crate::menu::MenuRole;

/// Help (Yelp) from both sources: About Help to AppName (the frame's
/// About, once); [New Window, Find in Page…, Print…] to File (New Window
/// and Print vote File by verb, Find in Page Edit: a majority); the page
/// and All Help sections to View (no votes); nothing else in AppName.
#[test]
fn yelp_primary_menu_from_either_source() {
    for (source, menus) in [
        ("harvest", harvested(YELP)),
        ("module", exported(YELP, "Help", true)),
    ] {
        let f = frame_of("Help", menus);
        assert_eq!(
            f.keys(),
            ["app", "file", "edit", "view", "window", "help"],
            "{source}"
        );
        assert_eq!(app_items(&f), ["About Help"], "{source}");
        assert_eq!(
            menu_labels(&f, "file"),
            v(&["New Window", "Find in Page…", "Print…", "—", "Close Window"]),
            "{source}"
        );
        assert_eq!(
            menu_labels(&f, "view"),
            v(&[
                "Previous Page",
                "Next Page",
                "—",
                "All Help",
                "—",
                "[fullscreen]"
            ]),
            "{source}"
        );
        let all: Vec<String> = f
            .menus
            .iter()
            .flat_map(|m| menu_labels(&f, &m.key))
            .collect();
        assert_eq!(
            all.iter().filter(|l| l.contains("About")).count(),
            1,
            "{source}: {all:?}"
        );
    }
}

/// Calculator: New Window to File (its action's role); Clear History
/// (`win.clear`: the verb `clear`, D-verbs) to Edit; the four
/// number-format radios to View by rule 4 (state); Preferences, Keyboard
/// Shortcuts, Help and About to the frame's places.
#[test]
fn calculator_primary_menu_from_either_source() {
    for (source, menus) in [
        ("harvest", harvested(CALCULATOR)),
        ("module", exported(CALCULATOR, "Calculator", true)),
    ] {
        let f = frame_of("Calculator", menus);
        assert_eq!(
            app_items(&f),
            ["About Calculator", "Preferences"],
            "{source}"
        );
        assert_eq!(
            menu_labels(&f, "file"),
            v(&["New Window", "—", "Close Window"]),
            "{source}"
        );
        assert_eq!(
            menu_labels(&f, "edit").last().map(String::as_str),
            Some("Clear History"),
            "{source}: {:?}",
            menu_labels(&f, "edit")
        );
        assert_eq!(
            menu_labels(&f, "view"),
            v(&[
                "Automatic",
                "Fixed",
                "Scientific",
                "Engineering",
                "—",
                "[fullscreen]"
            ]),
            "{source}"
        );
        assert_eq!(
            menu_labels(&f, "help"),
            v(&["Keyboard Shortcuts", "Help"]),
            "{source}"
        );
    }
}

/// Image Viewer (Loupe): [Set as Background…, Delete] goes to Edit whole:
/// Delete (`win.trash`) votes Edit by the verb `trash` (D-verbs), Set as
/// Background (`win.set-background`) casts no vote, so the section's one
/// vote decides (a section is placed whole; it is not split). Its About
/// is `win.about`: the frame's About by dedupe.
#[test]
fn loupe_primary_menu_from_either_source() {
    for (source, menus) in [
        ("harvest", harvested(LOUPE)),
        ("module", exported(LOUPE, "Image Viewer", true)),
    ] {
        let f = frame_of("Image Viewer", menus);
        assert_eq!(app_items(&f), ["About Image Viewer"], "{source}");
        assert_eq!(
            menu_labels(&f, "file"),
            v(&[
                "New Window",
                "Open…",
                "—",
                "Open With…",
                "Print…",
                "—",
                "Close Window"
            ]),
            "{source}"
        );
        assert!(
            menu_labels(&f, "edit").ends_with(&v(&["—", "Set as Background…", "Delete"])),
            "{source}: {:?}",
            menu_labels(&f, "edit")
        );
        assert_eq!(menu_labels(&f, "view"), v(&["[fullscreen]"]), "{source}");
        assert_eq!(
            menu_labels(&f, "help"),
            v(&["Keyboard Shortcuts", "Help"]),
            "{source}"
        );
    }
}

/// The module's marked primary menu and the harvest's primary menu give
/// the same frame, menu by menu, item by item.
#[test]
fn the_module_and_the_harvest_place_a_primary_menu_alike() {
    for (name, spec) in [
        ("Help", YELP),
        ("Calculator", CALCULATOR),
        ("Image Viewer", LOUPE),
    ] {
        let harvest = frame_of(name, harvested(spec));
        let module = frame_of(name, exported(spec, name, true));
        assert_eq!(shape(&module), shape(&harvest), "{name}");
    }
}

/// The `app` mark moves no section to AppName: only About and
/// Preferences land there, and no source menu is tagged App. Without the
/// mark the module's menu, labelled with the app's name, is untitled
/// (`frame::untitled::is_untitled`): placed by vote like the marked one,
/// which gives these menus the same frame (their role-less sections vote
/// the same split or whole), so the mark no longer changes where a
/// section goes.
#[test]
fn the_app_mark_moves_no_section_to_appname() {
    for (name, spec) in [
        ("Help", YELP),
        ("Calculator", CALCULATOR),
        ("Image Viewer", LOUPE),
    ] {
        let marked = frame_of(name, exported(spec, name, true));
        let app = app_items(&marked);
        assert!(
            app.iter()
                .all(|l| l.starts_with("About") || l == "Preferences"),
            "{name}: {app:?}"
        );
        assert!(
            marked
                .menus
                .iter()
                .all(|m| m.key == "app" || m.label != name || m.key == "help"),
            "{name}"
        );
        // Harvest-tagged role menus come out of the mark, not one App menu.
        let roles: Vec<_> = exported(spec, name, true).iter().map(|m| m.role).collect();
        assert!(!roles.contains(&Some(MenuRole::App)), "{name}: {roles:?}");
        // Unmarked: one menu, untagged, and the same frame.
        let unmarked = exported(spec, name, false);
        assert_eq!(unmarked.iter().map(|m| m.role).collect::<Vec<_>>(), [None], "{name}");
        assert_eq!(shape(&frame_of(name, unmarked)), shape(&marked), "{name}");
    }
}

/// Text Editor: a section mixing roles is split item by item from either
/// source, as the harvest always did: Find/Replace to Edit, Print to File
/// (a vote of the whole section would tie: View).
#[test]
fn text_editor_primary_menu_from_either_source() {
    for (source, menus) in [("harvest", harvested(TEXT_EDITOR)), ("module", exported(TEXT_EDITOR, "Text Editor", true))] {
        let f = frame_of("Text Editor", menus);
        assert_eq!(app_items(&f), ["About Text Editor", "Preferences"], "{source}");
        assert_eq!(
            menu_labels(&f, "file"),
            v(&["New Window", "—", "Save", "Save As…", "—", "Print…", "—", "Close Window"]),
            "{source}"
        );
        assert!(menu_labels(&f, "edit").ends_with(&v(&["—", "Find/Replace…"])), "{source}: {:?}", menu_labels(&f, "edit"));
        // Then the frame's own Help (F1): the app has none.
        assert_eq!(menu_labels(&f, "help"), v(&["Keyboard Shortcuts", "Help"]), "{source}");
    }
}
