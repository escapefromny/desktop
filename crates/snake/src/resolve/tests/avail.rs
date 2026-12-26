//! Availability across source kinds (`resolve::avail::Sources`): AT-SPI
//! presence, L1-4's absent-means-disabled, widget-scoped names, GTK3
//! state, and fallback to keystrokes when a source cannot be read.

use super::*;
use crate::menu::avail::{choose, Avail, Availability};
use crate::resolve::avail::Sources;

fn with(atspi: Option<&[&str]>, gtk3: bool) -> Sources {
    Sources { atspi: atspi.map(names), gtk3, ..Sources::default() }
}

fn item(sources: Vec<Source>) -> Item {
    let mut item = Item::item("X");
    item.sources = sources;
    item
}

#[test]
fn an_atspi_action_is_enabled_when_listed_and_disabled_when_absent() {
    let save = item(vec![atspi("page.save"), keys("<Primary>s")]);
    let listed = with(Some(&["page.save"]), false);
    assert_eq!(choose(&save, &listed), (Some(&save.sources[0]), true));
    // L1-4: known to the app and absent now: disabled, no keystroke.
    let absent = with(Some(&["page.print"]), false);
    assert_eq!(choose(&save, &absent), (Some(&save.sources[0]), false));
    assert_eq!(absent.check(&save, &save.sources[0]), Avail::Disabled);
}

#[test]
fn an_unread_list_falls_back_to_the_keystroke() {
    let save = item(vec![atspi("page.save"), keys("<Primary>s")]);
    let unread = with(None, false);
    assert_eq!(unread.check(&save, &save.sources[0]), Avail::Missing);
    assert_eq!(choose(&save, &unread), (Some(&save.sources[1]), true));
    // No keystroke: disabled.
    let bare = item(vec![atspi("page.save")]);
    assert_eq!(choose(&bare, &unread), (None, false));
}

#[test]
fn an_absent_widget_action_falls_back_to_the_keystroke() {
    // Listed on the focused widget only: absent means the focus is
    // elsewhere, and the keystroke reaches the focused widget.
    let undo = item(vec![atspi("text.undo"), keys("<Primary>z")]);
    let elsewhere = with(Some(&["page.save"]), false);
    assert_eq!(elsewhere.check(&undo, &undo.sources[0]), Avail::Missing);
    assert_eq!(choose(&undo, &elsewhere), (Some(&undo.sources[1]), true));
    let here = with(Some(&["text.undo"]), false);
    assert_eq!(choose(&undo, &here), (Some(&undo.sources[0]), true));
}

#[test]
fn exported_first_then_atspi() {
    // A harvested win. item: exported (not exported here: missing), then
    // the AT-SPI action.
    let open = item(vec![gtk("win.open"), atspi("win.open")]);
    assert_eq!(choose(&open, &with(Some(&["win.open"]), false)), (Some(&open.sources[1]), true));
    assert_eq!(choose(&open, &with(Some(&["window.close"]), false)), (Some(&open.sources[1]), false));
}

#[test]
fn a_window_that_lists_no_gaction_has_no_atspi_source() {
    // M1b-4: a GTK3 frame lists no GAction, so no AT-SPI action source can
    // exist there: the item falls back to its keystroke, not greyed out.
    let save = item(vec![gtk("win.save"), atspi("win.save"), keys("<Primary>s")]);
    let gtk3 = with(Some(&[]), false);
    assert_eq!(gtk3.check(&save, &save.sources[1]), Avail::Missing);
    assert_eq!(choose(&save, &gtk3), (Some(&save.sources[2]), true));
    let bare = item(vec![atspi("win.save")]);
    assert_eq!(choose(&bare, &gtk3), (None, false));
}

/// The curated item `{"label": label, "accel": accel, "sources": [{"action": action}]}`.
fn curated(label: &str, accel: &str, action: &str) -> Item {
    let text = format!(
        r#"{{"format": 2, "menus": [{{"role": "app", "items": [
            {{"label": "{label}", "accel": "{accel}", "sources": [{{"action": "{action}"}}]}}]}}]}}"#
    );
    let loaded = crate::config::curated::parse(&text, std::path::Path::new("t.json")).unwrap().unwrap();
    loaded.menus[0].children[0].clone()
}

#[test]
fn a_curated_app_action_falls_back_to_its_keystroke_with_atspi_on() {
    // The review's probe (M1b-4): app.preferences not exported (DescribeAll
    // timed out, or no action path) and AT-SPI readable. AT-SPI never
    // lists app. actions, so the item has no AT-SPI source and runs by its
    // keystroke, as it does with AT-SPI off.
    let prefs = curated("Preferences", "<Primary>comma", "app.preferences");
    assert_eq!(prefs.sources, [gtk("app.preferences"), keys("<Primary>comma")]);
    let expected = (Some(&prefs.sources[1]), true);
    assert_eq!(choose(&prefs, &with(None, false)), expected, "AT-SPI off");
    assert_eq!(choose(&prefs, &with(Some(&["window.close", "win.save"]), false)), expected, "AT-SPI on");
    // A win. action keeps its AT-SPI source, and L1-4 for it.
    let save = curated("Save", "<Primary>s", "win.save");
    assert_eq!(save.sources, [gtk("win.save"), atspi("win.save"), keys("<Primary>s")]);
    assert_eq!(choose(&save, &with(Some(&["window.close"]), false)), (Some(&save.sources[1]), false));
    assert_eq!(choose(&save, &with(Some(&["win.save"]), false)), (Some(&save.sources[1]), true));
}

#[test]
fn gtk3_nodes_take_the_state_read_on_open() {
    let mut node = item(vec![Source::Gtk3Node { path: "/1".into() }]);
    assert_eq!(choose(&node, &with(None, true)), (Some(&node.sources[0]), true));
    node.enabled = false;
    assert_eq!(choose(&node, &with(None, true)), (Some(&node.sources[0]), false));
    // Not read on this open (slow app): missing, so disabled.
    node.enabled = true;
    assert_eq!(choose(&node, &with(None, false)), (None, false));
    let empty = item(vec![Source::Gtk3Node { path: String::new() }]);
    assert_eq!(choose(&empty, &with(None, true)), (None, false));
}

#[test]
fn other_sources_are_answered_as_before() {
    let s = with(Some(&[]), true);
    let k = item(vec![keys("<Primary>c")]);
    assert_eq!(choose(&k, &s), (Some(&k.sources[0]), true));
    let url = item(vec![Source::Url("https://example.org".into())]);
    assert_eq!(choose(&url, &s), (Some(&url.sources[0]), true));
    let missing = item(vec![gtk("app.about")]);
    assert_eq!(choose(&missing, &s), (None, false));
}
