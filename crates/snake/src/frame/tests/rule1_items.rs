//! gtk4-inject-r4 H, rule 1 per item: in an untitled menu, the items run
//! by an app-level standard action go to the frame's place for it (About,
//! Preferences, Quit: AppName; Keyboard Shortcuts, Help: Help), at any
//! depth, each shown once; every other section is placed by vote (rules 2
//! to 5). No menu goes to AppName whole, whether it is the app's primary
//! menu or holds one of those commands.

use super::untitled::{at, untitled};
use super::*;
use crate::menu::MenuRole;

fn built(menus: Vec<Item>) -> Frame {
    frame(menus)
}

/// AppName's items before the shell's builtins.
fn app_items(f: &Frame) -> Vec<String> {
    labels(f, "app")
        .into_iter()
        .take_while(|l| l != "[hide-app]")
        .filter(|l| l != "—")
        .collect()
}

fn count(f: &Frame, label: &str) -> usize {
    everywhere(f).iter().filter(|(_, l)| l == label).count()
}

/// No separator at either end of a frame menu, and never two in a row.
fn assert_tidy(f: &Frame) {
    for m in &f.menus {
        let l = labels(f, &m.key);
        assert_ne!(l.first().map(String::as_str), Some("—"), "{}: {l:?}", m.key);
        assert_ne!(l.last().map(String::as_str), Some("—"), "{}: {l:?}", m.key);
        assert!(
            !l.windows(2).any(|w| w[0] == "—" && w[1] == "—"),
            "{}: {l:?}",
            m.key
        );
    }
}

#[test]
fn a_menu_holding_an_app_command_is_placed_section_by_section() {
    for action in [
        "app.preferences",
        "app.about",
        "app.quit",
        "app.settings",
        "app.show-about",
    ] {
        let m = untitled(vec![
            at("Sign", "doc.sign"),
            sep(),
            gm("It", action),
            at("Frob", "doc.frob"),
        ]);
        let f = built(vec![m]);
        assert_eq!(
            labels(&f, "file"),
            ["Sign", "—", "Close Window"],
            "{action}"
        );
        // Frob, left alone in its section, has no vote: View.
        assert_eq!(
            labels(&f, "view"),
            ["Frob", "—", "[fullscreen]"],
            "{action}"
        );
        assert!(!app_items(&f).contains(&"Sign".to_string()), "{action}");
        assert!(!app_items(&f).contains(&"Frob".to_string()), "{action}");
    }
}

#[test]
fn a_primary_menu_is_placed_section_by_section() {
    let primary = menu(
        "",
        vec![
            at("Sign", "doc.sign"),
            sep(),
            at("Zoom", "doc.zoom"),
            sep(),
            gm("About Foo", "app.about"),
        ],
    )
    .with_role(MenuRole::Untitled { primary: true });
    let f = built(vec![primary]);
    assert_eq!(app_items(&f), ["About Foo"]);
    assert_eq!(labels(&f, "file"), ["Sign", "—", "Close Window"]);
    assert_eq!(labels(&f, "view"), ["Zoom", "—", "[fullscreen]"]);
    assert_tidy(&f);
}

#[test]
fn each_app_level_command_in_a_submenu_goes_to_its_place() {
    for (action, key, label) in [
        ("app.about", "app", "About Foo"),
        ("app.show-about", "app", "About Foo"),
        ("app.preferences", "app", "Preferences"),
        ("app.settings", "app", "Settings"),
        ("app.show-preferences", "app", "Preferences"),
        ("app.shortcuts", "help", "Keyboard Shortcuts"),
        ("win.show-help-overlay", "help", "Keyboard Shortcuts"),
        ("app.help", "help", "Help"),
        ("win.show-help", "help", "Help"),
    ] {
        let m = untitled(vec![
            at("Sign", "doc.sign"),
            sep(),
            menu("More", vec![gm(label, action), at("Frob", "doc.frob")]),
        ]);
        let f = built(vec![m]);
        assert_eq!(count(&f, label), 1, "{action}: {:?}", everywhere(&f));
        assert!(
            labels(&f, key).contains(&label.to_string()),
            "{action}: {:?}",
            everywhere(&f)
        );
        // The submenu keeps the rest, placed by its votes (none: View).
        let more = f
            .menu("k:view")
            .unwrap()
            .items
            .iter()
            .find(|i| i.label == "More")
            .expect("More in View");
        assert_eq!(
            more.children
                .iter()
                .map(|i| i.label.as_str())
                .collect::<Vec<_>>(),
            ["Frob"],
            "{action}"
        );
    }
}

#[test]
fn a_nested_quit_merges_into_the_shells_quit() {
    let m = untitled(vec![
        at("Sign", "doc.sign"),
        sep(),
        menu("More", vec![gm("Quit", "app.quit")]),
    ]);
    let f = built(vec![m]);
    assert_eq!(count(&f, "Quit"), 0, "{:?}", everywhere(&f));
    assert_eq!(count(&f, "[quit-app]"), 1);
    // The submenu emptied: gone, with its section.
    assert_eq!(count(&f, "More"), 0, "{:?}", everywhere(&f));
    assert_tidy(&f);
}

/// The app-scope rule (RB2-3): About, Preferences and Quit by an `app.`
/// action only; Keyboard Shortcuts and Help by an `app.` or `win.` one,
/// the scopes of the standard names (`actions::standard`: GTK's own
/// `win.show-help-overlay`). Anything else stays where the app put it.
#[test]
fn rule_1_takes_only_app_level_scopes() {
    for action in [
        "win.about",
        "doc.settings",
        "win.preferences",
        "window.quit",
        "appx.about",
        "doc.help",
        "page.shortcuts",
        "about",
        // The scope is all of the name before its last `.`: a document's
        // Help as the module names it, and others nested in a scope.
        "win.efny.doc.help",
        "win.efny.app.about",
        "app.efny.about",
    ] {
        let m = untitled(vec![
            at("Sign", "doc.sign"),
            sep(),
            menu("More", vec![gm("It", action)]),
        ]);
        let f = built(vec![m]);
        let more = f
            .menus
            .iter()
            .flat_map(|m| &m.items)
            .find(|i| i.label == "More");
        let kept = more.map(|m| {
            m.children
                .iter()
                .map(|i| i.label.as_str())
                .collect::<Vec<_>>()
        });
        assert_eq!(kept, Some(vec!["It"]), "{action}: {:?}", everywhere(&f));
        assert!(!app_items(&f).contains(&"It".to_string()), "{action}");
    }
}

#[test]
fn a_command_the_frame_shows_already_shows_once() {
    // The app's Help menu holds About and Help; the untitled menu holds
    // them again, nested.
    let help = menu(
        "Help",
        vec![gm("About Foo", "app.about"), gm("Help", "app.help")],
    );
    let m = untitled(vec![
        at("Sign", "doc.sign"),
        sep(),
        menu(
            "More",
            vec![gm("About Foo", "app.about"), gm("Help", "app.help")],
        ),
    ]);
    let f = built(vec![help, m]);
    assert_eq!(count(&f, "About Foo"), 1, "{:?}", everywhere(&f));
    assert_eq!(count(&f, "Help"), 1, "{:?}", everywhere(&f));
    assert_eq!(count(&f, "More"), 0, "{:?}", everywhere(&f));
    // Two untitled menus with the same commands, one nested.
    let a = untitled(vec![
        gm("Prefs", "app.preferences"),
        sep(),
        at("Sign", "doc.sign"),
    ]);
    let b = untitled(vec![menu(
        "More",
        vec![gm("Prefs", "app.preferences"), gm("Keys", "app.shortcuts")],
    )]);
    let c = untitled(vec![menu("Again", vec![gm("Keys", "app.shortcuts")])]);
    let f = built(vec![a, b, c]);
    assert_eq!(app_items(&f), ["Prefs"]);
    assert_eq!(count(&f, "Prefs"), 1);
    assert_eq!(count(&f, "Keys"), 1);
    assert_eq!(labels(&f, "help")[0], "Keys");
    assert_tidy(&f);
}

/// The item already in the frame's place keeps it: a later copy is the
/// one left out, from the frame's menus or another untitled menu.
#[test]
fn the_first_item_for_a_command_keeps_its_place() {
    let help = menu("Help", vec![gm("Help", "app.help")]);
    let m = untitled(vec![at("Sign", "doc.sign"), sep(), menu("More", vec![gm("Manual", "app.help")])]);
    let f = built(vec![help, m]);
    assert_eq!(labels(&f, "help"), ["Help"]);
    let a = untitled(vec![menu("One", vec![gm("Settings", "app.settings")])]);
    let b = untitled(vec![menu("Two", vec![gm("Prefs", "app.preferences")])]);
    assert_eq!(app_items(&built(vec![a.clone(), b.clone()])), ["Settings"]);
    assert_eq!(app_items(&built(vec![b, a])), ["Prefs"]);
}

#[test]
fn a_nested_help_takes_the_frames_help_place() {
    let m = untitled(vec![
        at("Sign", "doc.sign"),
        sep(),
        menu("More", vec![gm("Manual", "app.help")]),
    ]);
    let f = built(vec![m]);
    // The app's item in the baseline's place: one Help, the app's.
    assert_eq!(labels(&f, "help"), ["Manual"]);
    assert!(find(&f, "help", "Manual")
        .sources
        .iter()
        .any(|s| matches!(s, Source::GMenu { action, .. } if action == "app.help")));
}

#[test]
fn emptied_sections_disappear_and_the_rest_keep_order_and_separation() {
    let m = untitled(vec![
        gm("About Foo", "app.about"),
        sep(),
        at("Save", "doc.save"),
        sep(),
        at("Zoom In", "doc.zoom-in"),
        sep(),
        gm("Quit", "app.quit"),
        gm("Prefs", "app.preferences"),
        sep(),
        at("Print", "doc.print"),
        sep(),
        menu("More", vec![gm("Help", "app.help")]),
    ]);
    let f = built(vec![m]);
    assert_eq!(app_items(&f), ["About Foo", "Prefs"]);
    assert_eq!(
        labels(&f, "file"),
        ["Save", "—", "Print", "—", "Close Window"]
    );
    assert_eq!(labels(&f, "view"), ["Zoom In", "—", "[fullscreen]"]);
    assert_eq!(labels(&f, "help"), ["Help"]);
    assert_tidy(&f);
}
