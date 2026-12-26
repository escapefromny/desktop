//! Rule 1 (gtk4-inject-r4 H) takes app-level commands out of an untitled
//! menu's submenus, and a submenu it empties goes (R4-1). A submenu it
//! took nothing from stays, whatever it holds: a lazily served submenu
//! (a GMenuModel's nested submenu, read only when it opens; a dbusmenu
//! submenu not primed yet) has no children when the frame is built, and
//! is a visible entry all the same.

use super::untitled::{at, untitled};
use super::*;
use crate::menu::MenuRole;

/// A submenu its source serves lazily: an id, no children read yet.
fn lazy(label: &str, id: &str) -> Item {
    let mut item = menu(label, vec![]);
    item.submenu_id = id.into();
    item
}

/// The submenu labelled `label` in frame menu `key`.
fn submenu<'a>(f: &'a Frame, key: &str, label: &str) -> &'a Item {
    let item = find(f, key, label);
    assert_eq!(item.kind, Kind::Submenu, "{label} in {key}");
    item
}

fn child_labels(item: &Item) -> Vec<String> {
    item.children.iter().map(show).collect()
}

fn count(f: &Frame, label: &str) -> usize {
    everywhere(f).iter().filter(|(_, l)| l == label).count()
}

#[test]
fn a_lazy_submenu_of_an_untitled_menu_stays() {
    for role in [MenuRole::Untitled { primary: false }, MenuRole::Untitled { primary: true }] {
        for id in ["g:7", "d:3"] {
            let m = menu("", vec![gm("Zoom In", "win.zoom-in"), lazy("Language", id)]).with_role(role);
            let f = frame(vec![m]);
            assert_eq!(labels(&f, "view"), ["Zoom In", "Language", "—", "[fullscreen]"], "{role:?} {id}");
            let language = submenu(&f, "view", "Language");
            assert_eq!((language.submenu_id.as_str(), language.children.len()), (id, 0), "{role:?}");
        }
    }
}

#[test]
fn a_lazy_submenu_two_levels_down_stays() {
    let m = untitled(vec![at("Frob", "win.frob"), menu("More", vec![lazy("Language", "g:7")])]);
    let f = frame(vec![m]);
    assert_eq!(labels(&f, "view"), ["Frob", "More", "—", "[fullscreen]"]);
    let more = submenu(&f, "view", "More");
    assert_eq!(child_labels(more), ["Language"]);
    assert_eq!(more.children[0].submenu_id, "g:7");
}

#[test]
fn a_lazy_submenu_beside_a_taken_command_stays() {
    // Rule 1 takes About out of More; Language keeps More open.
    let m = untitled(vec![at("Frob", "win.frob"), menu("More", vec![gm("About Foo", "app.about"), sep(), lazy("Language", "g:7")])]);
    let f = frame(vec![m]);
    assert_eq!(count(&f, "About Foo"), 1);
    assert_eq!(find(&f, "app", "About Foo").label, "About Foo");
    let more = submenu(&f, "view", "More");
    assert_eq!(child_labels(more), ["Language"]);
}

#[test]
fn a_submenu_rule_1_takes_nothing_from_stays_however_empty() {
    // Not lazy, and empty or separators only: rule 1 does not judge it
    // (before gtk4-inject-r4 H, nothing removed it either).
    for children in [vec![], vec![sep()], vec![sep(), sep()]] {
        let m = untitled(vec![at("Frob", "win.frob"), menu("Empty", children.clone())]);
        let f = frame(vec![m]);
        assert_eq!(labels(&f, "view"), ["Frob", "Empty", "—", "[fullscreen]"], "{children:?}");
    }
}

#[test]
fn a_submenu_rule_1_empties_goes_at_any_depth() {
    // Only app-level commands, or those and separators: emptied, gone.
    for children in [
        vec![gm("About Foo", "app.about")],
        vec![gm("About Foo", "app.about"), sep(), gm("Help", "app.help")],
        vec![menu("Inner", vec![gm("About Foo", "app.about")])],
        vec![sep(), menu("Inner", vec![sep(), gm("Help", "win.show-help")]), sep()],
    ] {
        let m = untitled(vec![at("Frob", "win.frob"), menu("More", children.clone())]);
        let f = frame(vec![m]);
        assert_eq!(labels(&f, "view"), ["Frob", "—", "[fullscreen]"], "{children:?}");
        assert_eq!(count(&f, "More") + count(&f, "Inner"), 0, "{children:?}");
    }
    // A section left with an emptied submenu only goes too.
    let m = untitled(vec![at("Frob", "win.frob"), sep(), menu("More", vec![gm("About Foo", "app.about")])]);
    let f = frame(vec![m]);
    assert_eq!(labels(&f, "view"), ["Frob", "—", "[fullscreen]"]);
    assert_eq!(count(&f, "About Foo"), 1);
}
