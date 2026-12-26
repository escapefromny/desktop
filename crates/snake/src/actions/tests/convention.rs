//! Step 5's keystroke convention (R2-2): known when the window exports
//! GTK actions or AT-SPI found its application; snake's default menus,
//! all keystroke guesses, only for a known app.

use super::exported;
use crate::actions::standard::step_five;
use crate::actions::ActionTable;
use crate::frame::Convention;
use crate::menu::Item;

fn labels(menus: &[Item]) -> Vec<String> {
    menus.iter().map(|m| m.label.clone()).collect()
}

#[test]
fn nothing_exported_and_no_atspi_app_is_unknown_with_no_menus() {
    let (menus, convention) = step_five(&ActionTable::default(), false);
    assert_eq!(convention, Convention::Unknown);
    assert!(menus.is_empty(), "{:?}", labels(&menus));
}

#[test]
fn an_atspi_app_alone_is_known_and_gets_the_defaults() {
    let (menus, convention) = step_five(&ActionTable::default(), true);
    assert_eq!(convention, Convention::Gtk);
    assert_eq!(labels(&menus), ["File", "Edit", "View"]);
    assert!(
        menus.iter().all(|m| m.provenance == "curated"),
        "the default menus"
    );
}

#[test]
fn exported_actions_alone_make_the_app_known() {
    // Even ones the name table does not use: the window speaks org.gtk.Actions.
    let (menus, convention) = step_five(&exported(&["win.frob"]), false);
    assert_eq!(convention, Convention::Gtk);
    assert_eq!(labels(&menus), ["File", "Edit", "View"]);
    // With standard names, the standard menus come first.
    let (menus, convention) = step_five(&exported(&["app.quit", "win.undo"]), false);
    assert_eq!(convention, Convention::Gtk);
    assert_eq!(labels(&menus), ["", "Edit", "File", "Edit", "View"]);
}
