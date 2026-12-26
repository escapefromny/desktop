//! GMenuModel items with a target through the model (P2-5): the target
//! read from the fetched id, written back into the offered id, and kept
//! apart when deciding whether two items are the same command.

use super::avail::Exported;
use super::wire::{from_wire, to_wire, Origin};
use super::{Item, Source};
use crate::frame::keys::same_command;
use crate::gmenu::Target;
use crate::model::MenuItem;

fn fetched(id: &str, action: &str) -> MenuItem {
    MenuItem {
        id: id.into(),
        label: "Item".into(),
        item_type: "item".into(),
        enabled: true,
        action: action.into(),
        ..MenuItem::default()
    }
}

fn gmenu(action: &str, target: Option<&str>) -> Source {
    Source::GMenu { action: action.into(), target: target.map(Target::string) }
}

fn typed(action: &str, sig: &str, text: &str) -> Source {
    Source::GMenu { action: action.into(), target: Some(Target { sig: sig.into(), text: text.into() }) }
}

#[test]
fn the_target_comes_from_the_fetched_id() {
    for (id, action, source) in [
        ("g:win.mode::basic", "win.mode", gmenu("win.mode", Some("basic"))),
        ("g:win.mode::", "win.mode", gmenu("win.mode", Some(""))),
        ("g:win.mode::a::b", "win.mode", gmenu("win.mode", Some("a::b"))),
        // GTK's `::` is a string target; other types say theirs (RB-6).
        ("g:win.zoom::2", "win.zoom", gmenu("win.zoom", Some("2"))),
        ("g:win.zoom(int32 2)", "win.zoom", typed("win.zoom", "i", "2")),
        ("g:win.sci(boolean true)", "win.sci", typed("win.sci", "b", "true")),
        // A malformed typed target carries none.
        ("g:win.zoom(int32 x)", "win.zoom", gmenu("win.zoom", None)),
        // Without a target, as before.
        ("g:win.grid", "win.grid", gmenu("win.grid", None)),
        // An id that names another action, or none, carries no target.
        ("g:win.other::x", "win.mode", gmenu("win.mode", None)),
        ("", "win.mode", gmenu("win.mode", None)),
        ("win.mode::x", "win.mode", gmenu("win.mode", None)),
        ("g:bad name::x", "win.mode", gmenu("win.mode", None)),
    ] {
        let item = from_wire(&fetched(id, action), Origin::GMenu);
        assert_eq!(item.sources, [source], "{id}");
        assert_eq!(item.action_name(), Some(action), "{id}");
    }
    // Only GMenuModel ids carry a target this way.
    assert_eq!(from_wire(&fetched("d:3", "3"), Origin::Dbusmenu).sources, [Source::Dbusmenu { id: 3 }]);
}

#[test]
fn the_offered_id_carries_the_target_and_the_action_stays_bare() {
    for (id, action) in [
        ("g:win.mode::basic", "win.mode"),
        ("g:win.mode::", "win.mode"),
        ("g:win.grid", "win.grid"),
        ("g:win.zoom::2", "win.zoom"),
        ("g:win.zoom(int32 2)", "win.zoom"),
        ("g:win.zoom(uint64 18446744073709551615)", "win.zoom"),
    ] {
        let mi = to_wire(&from_wire(&fetched(id, action), Origin::GMenu), &Exported);
        assert_eq!((mi.id.as_str(), mi.action.as_str()), (id, action));
    }
}

#[test]
fn radios_of_one_action_are_different_commands() {
    let radio = |t: Option<&str>| Item::item("Mode").with_source(gmenu("win.mode", t));
    assert!(!same_command(&radio(Some("basic")), &radio(Some("advanced"))));
    assert!(!same_command(&radio(Some("basic")), &radio(None)));
    assert!(same_command(&radio(Some("basic")), &radio(Some("basic"))));
    assert!(same_command(&radio(None), &radio(None)));
    // The same action and target from another source is the same command.
    let exported = Item::item("Mode").with_source(Source::GtkAction { name: "win.mode".into(), target: Some("basic".into()) });
    assert!(same_command(&radio(Some("basic")), &exported));
    assert_eq!(radio(Some("basic")).action_target(), Some("basic"));
    assert_eq!(radio(None).action_target(), None);
}

#[test]
fn a_string_and_a_number_with_the_same_text_are_different_commands() {
    let item = |s: Source| Item::item("Two").with_source(s);
    let (text, int) = (item(gmenu("win.zoom", Some("2"))), item(typed("win.zoom", "i", "2")));
    assert!(!same_command(&text, &int));
    assert!(!same_command(&int, &item(typed("win.zoom", "u", "2"))));
    assert!(same_command(&int, &item(typed("win.zoom", "i", "2"))));
    // A curated target is text read as the action's type: it matches either.
    let exported = item(Source::GtkAction { name: "win.zoom".into(), target: Some("2".into()) });
    assert!(same_command(&int, &exported) && same_command(&text, &exported));
    assert_eq!(int.action_target(), Some("2"));
}
