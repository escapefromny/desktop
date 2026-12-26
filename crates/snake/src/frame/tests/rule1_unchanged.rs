//! What gtk4-inject-r4 H's rule 1 leaves as it was: a curated menu
//! tagged `app` (assumption A1: the human's placement, not rule 1) and
//! loose top-level items (A3: an old GTK app menu, a dbusmenu root) still
//! go to AppName.

use super::untitled::APP;
use super::*;
use crate::menu::MenuRole;

fn built(menus: Vec<Item>) -> Frame {
    frame(menus)
}

fn app_items(f: &Frame) -> Vec<String> {
    labels(f, "app").into_iter().take_while(|l| l != "[hide-app]").filter(|l| l != "—").collect()
}

fn count(f: &Frame, label: &str) -> usize {
    everywhere(f).iter().filter(|(_, l)| l == label).count()
}

/// A1: a curated menu tagged `app` is the human's placement: its items go
/// to AppName, About and Preferences to their places first.
#[test]
fn a_curated_menu_tagged_app_still_goes_to_appname() {
    let curated = menu(
        APP,
        vec![
            keys("Sign", "<Primary>F2"),
            gm("About Foo", "app.about"),
            gm("Zoom", "win.zoom-in"),
        ],
    )
    .with_role(MenuRole::App);
    let f = built(vec![curated]);
    assert_eq!(app_items(&f), ["About Foo", "Sign", "Zoom"]);
}

/// A3: loose top-level items (an old GTK app menu, a dbusmenu root) go to
/// AppName.
#[test]
fn loose_top_level_items_still_go_to_appname() {
    let f = built(vec![
        gm("New Connection", "app.new-connection"),
        gm("About Foo", "app.about"),
        gm("Quit", "app.quit"),
    ]);
    assert_eq!(app_items(&f), ["About Foo", "New Connection"]);
    assert_eq!(count(&f, "Quit"), 0);
}
