//! Dedupe by canonical key: About, Preferences and Quit land in AppName,
//! and app items replace the baseline item they stand for, in its place.

use super::*;
use crate::frame::keys::{action_key, dedupe_key, normalize_accel};

#[test]
fn about_and_quit_land_in_appname_wherever_the_app_put_them() {
    let f = frame(vec![
        menu("File", vec![gm("New", "app.new"), sep(), gm("Quit", "app.quit")]),
        menu("Help", vec![gm("About Foo", "app.about")]),
    ]);
    // The app's Quit merges into the frame's builtin Quit (R3-3).
    assert_eq!(labels(&f, "app"), ["About Foo", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
    assert_eq!(labels(&f, "file"), ["New", "—", "Close Window"]);
    assert_eq!(labels(&f, "help"), ["Help"], "Keyboard Shortcuts: no frame item (R2-2)");
    assert!(!render_ids(&f, "app").contains(&"g:app.quit".to_string()));
}

#[test]
fn preferences_lands_after_about_in_appname() {
    let f = frame(vec![menu(
        "Edit",
        vec![gm("Preferences", "app.preferences"), gm("About", "app.about"), gm("Find", "win.find")],
    )]);
    assert_eq!(labels(&f, "app")[..3], ["About", "Preferences", "—"]);
    assert!(!labels(&f, "edit").contains(&"Preferences".to_string()));
}

#[test]
fn quit_keeps_the_builtin_when_the_app_has_none() {
    let f = frame(vec![menu("File", vec![gm("Save", "app.save")])]);
    assert_eq!(labels(&f, "app").last().unwrap(), "[quit-app]");
}

#[test]
fn each_command_appears_once() {
    let f = frame(vec![
        menu("File", vec![gm("Quit", "app.quit"), gm("Undo", "win.undo")]),
        menu("Edit", vec![gm("Undo", "win.undo"), gm("Quit", "app.quit")]),
    ]);
    let all = everywhere(&f);
    // Quit once: the builtin, both app items merged into it (R3-3).
    assert_eq!(all.iter().filter(|(_, l)| l == "Quit").count(), 0);
    assert_eq!(all.iter().filter(|(_, l)| l == "[quit-app]").count(), 1);
    assert_eq!(all.iter().filter(|(_, l)| l == "Undo").count(), 1);
}

#[test]
fn an_app_undo_replaces_the_baseline_in_place_keeping_its_keystroke() {
    let f = frame(vec![menu("Edit", vec![gm("Undo Typing", "win.undo"), gm("Find", "win.find")])]);
    assert_eq!(labels(&f, "edit"), ["Undo Typing", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find"]);
    let undo = find(&f, "edit", "Undo Typing");
    assert_eq!(
        undo.sources,
        vec![Source::GMenu { action: "win.undo".into(), target: None }, Source::Keys { accel: "<Primary>z".into() }]
    );
    // The baseline's keystroke is a fallback, not the app's accelerator:
    // not shown while the action runs the item (R2-1).
    assert_eq!(undo.accel, "");
    assert_eq!(render_ids(&f, "edit")[0], "g:win.undo");
}

#[test]
fn the_apps_own_accel_is_kept_when_it_has_one() {
    let f = frame(vec![menu("Edit", vec![gm("Copy", "win.copy").with_accel("<Primary><Shift>c")])]);
    assert_eq!(find(&f, "edit", "Copy").accel, "<Primary><Shift>c");
}

#[test]
fn a_disabled_app_item_stays_disabled_in_the_baselines_place() {
    let mut paste = gm("Paste", "win.paste");
    paste.enabled = false;
    let f = frame(vec![menu("Edit", vec![paste])]);
    let rendered = f.render("k:edit", &Exported).unwrap();
    let paste = rendered.iter().find(|m| m.label == "Paste").unwrap();
    assert!(!paste.enabled);
    assert_eq!(paste.id, "g:win.paste");
}

#[test]
fn baseline_keys_match_select_all_and_shortcut_aliases() {
    let f = frame(vec![
        menu("Edit", vec![gm("Select Everything", "win.select_all")]),
        menu("Help", vec![gm("Shortcuts", "win.show-help-overlay"), gm("Manual", "app.help")]),
    ]);
    assert_eq!(labels(&f, "edit")[6], "Select Everything");
    assert_eq!(labels(&f, "help"), ["Shortcuts", "Manual"]);
}

#[test]
fn an_app_fullscreen_toggle_replaces_the_builtin_and_keeps_its_state() {
    let mut fs = gm("Fullscreen", "win.toggle-fullscreen");
    fs.toggle = Some(crate::menu::Toggle::Check(true));
    let f = frame(vec![menu("View", vec![gm("Zoom In", "win.zoom-in"), fs])]);
    assert_eq!(labels(&f, "view"), ["Zoom In", "—", "Fullscreen"]);
    assert_eq!(find(&f, "view", "Fullscreen").toggle, Some(crate::menu::Toggle::Check(true)));
}

#[test]
fn close_is_close_window_only_in_the_window_scope() {
    assert_eq!(action_key("win.close"), Some("close-window"));
    assert_eq!(action_key("win.close-window"), Some("close-window"));
    assert_eq!(action_key("window.close"), Some("close-window"));
    assert_eq!(action_key("window.minimize"), None);
    assert_eq!(action_key("app.close"), None);
    assert_eq!(action_key("tab.close"), None);
    let f = frame(vec![menu("File", vec![gm("Close Tab", "tab.close"), gm("Close", "win.close")])]);
    assert_eq!(labels(&f, "file"), ["Close Tab", "—", "Close"]);
}

#[test]
fn a_window_close_item_with_any_label_takes_close_windows_place() {
    // L1-5: GtkWindow's window.close under a label the frame does not know
    // is still Close Window: it takes the baseline's place, once, rather
    // than staying beside a baseline Close Window.
    let atspi = |label: &str, action: &str| Item::item(label).with_source(Source::AtspiAction { name: action.into() });
    let f = frame(vec![menu("Datei", vec![gm("Speichern", "win.save"), atspi("Fenster schließen", "window.close")])]);
    assert_eq!(labels(&f, "file"), ["Speichern", "—", "Fenster schließen"]);
    let all = everywhere(&f);
    assert!(!all.iter().any(|(_, l)| l == "Close Window"), "{all:?}");
}

#[test]
fn a_settings_action_is_preferences() {
    // S1 alias: GNOME apps name Preferences `app.settings` as often as
    // `app.preferences`; with no keystroke or English label to go by, the
    // action name alone must move it into AppName.
    assert_eq!(action_key("app.settings"), Some("preferences"));
    assert_eq!(action_key("win.show-preferences"), Some("preferences"));
    let f = frame(vec![menu("Extras", vec![gm("Einstellungen", "app.settings"), gm("Frob", "app.frob")])]);
    assert_eq!(labels(&f, "app")[0], "Einstellungen");
    assert_eq!(labels(&f, "other:0"), ["Frob"]);
}

#[test]
fn keystroke_matches_dedupe_curated_items() {
    let f = frame(vec![menu(
        "Edit",
        vec![keys("Undo", "<Primary>z"), keys("Copy", "<Primary>c"), keys("Find", "<Primary>f")],
    )]);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All", "—", "Find"]);
}

#[test]
fn dbusmenu_items_dedupe_by_shown_shortcut_then_by_english_label() {
    let f = frame(vec![menu(
        "Edit",
        vec![dm("Copy", 1).with_accel("Ctrl+C"), dm("Paste", 2), dm("About Foo", 3), dm("Quit Foo", 4)],
    )]);
    assert_eq!(labels(&f, "edit"), ["Undo", "Redo", "—", "Cut", "Copy", "Paste", "Select All"]);
    assert_eq!(render_ids(&f, "edit")[4..6], ["d:1", "d:2"]);
    assert_eq!(labels(&f, "app")[0], "About Foo");
    // "Quit Foo" matched Quit by its label: merged into the builtin (R3-3).
    assert_eq!(labels(&f, "app").last().unwrap(), "[quit-app]");
    assert!(!everywhere(&f).iter().any(|(_, l)| l == "Quit Foo"));
}

#[test]
fn submenus_and_separators_never_dedupe() {
    assert_eq!(dedupe_key(&menu("Copy", vec![])), None);
    assert_eq!(dedupe_key(&sep()), None);
    assert_eq!(dedupe_key(&gm("Frob", "app.frob")), None);
}

#[test]
fn accelerators_compare_across_gtk_and_dbusmenu_syntax() {
    assert_eq!(normalize_accel("<Primary><Shift>z"), normalize_accel("Ctrl+Shift+Z"));
    assert_eq!(normalize_accel("<Shift><Control>Z"), normalize_accel("<Primary><Shift>z"));
    assert_eq!(normalize_accel("<Primary>question"), normalize_accel("Ctrl+?"));
    assert_eq!(normalize_accel("<Primary>comma"), normalize_accel("Ctrl+,"));
    assert_ne!(normalize_accel("<Primary>z"), normalize_accel("<Primary><Shift>z"));
    assert_eq!(normalize_accel(""), None);
    assert_eq!(normalize_accel("<Hyper>z"), None);
    assert_eq!(normalize_accel("<Primary"), None);
    assert_eq!(normalize_accel("<Primary>"), None);
}
