//! K1-2: items at the source's top level, outside any menu (an old-style
//! GTK app menu, a dbusmenu root holding items), are offered to dedupe and
//! the rest of them land in AppName.

use super::*;

fn app_menu() -> Vec<Item> {
    vec![gm("About Fake", "app.about"), gm("Preferences", "app.preferences"), gm("Quit", "app.quit")]
}

#[test]
fn an_old_style_app_menu_fills_appname() {
    let f = frame(app_menu());
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "window", "help"]);
    assert_eq!(
        labels(&f, "app"),
        ["About Fake", "Preferences", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
    // The app's Quit merged into the builtin (R3-3).
    assert!(!render_ids(&f, "app").contains(&"g:app.quit".to_string()));
}

#[test]
fn other_loose_items_go_to_appname_after_about_and_preferences() {
    let f = frame(vec![
        gm("New Window", "app.new-window"),
        sep(),
        gm("Keyboard Shortcuts", "win.show-help-overlay"),
        gm("About Fake", "app.about"),
        gm("Quit", "app.quit"),
        menu("Edit", vec![gm("Find", "win.find")]),
    ]);
    assert_eq!(
        labels(&f, "app"),
        ["About Fake", "—", "New Window", "—", "[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]
    );
    // A loose item with a frame place elsewhere goes there.
    assert_eq!(labels(&f, "help")[0], "Keyboard Shortcuts");
    assert_eq!(labels(&f, "edit").last().unwrap(), "Find");
}

#[test]
fn a_loose_duplicate_of_a_menu_item_goes() {
    let f = frame(vec![gm("Quit", "app.quit"), menu("File", vec![gm("Save", "app.save"), gm("Quit", "app.quit")])]);
    let all = everywhere(&f);
    // Neither shows: both merge into the builtin Quit (R3-3).
    assert_eq!(all.iter().filter(|(_, l)| l == "Quit").count(), 0, "{all:?}");
    assert_eq!(all.iter().filter(|(_, l)| l == "[quit-app]").count(), 1, "{all:?}");
}

#[test]
fn loose_separators_alone_add_nothing() {
    let f = frame(vec![sep(), sep()]);
    assert_eq!(labels(&f, "app"), ["[hide-app]", "[hide-others]", "[show-all]", "[app-extension]", "—", "[quit-app]"]);
}

#[test]
fn loose_items_do_not_shift_menu_roles_or_numbering() {
    let f = frame(vec![
        dm("Frob", 1),
        menu("Tools", vec![dm("Tool", 2)]),
        menu("Stuff", vec![gm("Save", "app.save")]),
    ]);
    assert_eq!(f.keys(), ["app", "file", "edit", "view", "other:0", "window", "help"]);
    assert_eq!(labels(&f, "other:0"), ["Tool"]);
    assert_eq!(labels(&f, "app")[0], "Frob");
}
