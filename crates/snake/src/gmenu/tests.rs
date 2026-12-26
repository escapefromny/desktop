//! GMenuModel items read into `MenuItem`s: ids, targets and toggles
//! (P2-5: a radio keeps its target).

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Value};

use super::actions_state::{ActionInfo, ActionStates};
use super::fetch::gmenu_item_to_menuitem;

fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
    OwnedValue::try_from(v.into()).unwrap()
}

fn entry(label: &str, action: &str, target: Option<OwnedValue>) -> HashMap<String, OwnedValue> {
    let mut e = HashMap::from([("label".to_string(), ov(label))]);
    if !action.is_empty() {
        e.insert("action".into(), ov(action));
    }
    if let Some(t) = target {
        e.insert("target".into(), t);
    }
    e
}

fn info(enabled: bool, param: &str, toggle_type: &str, toggle_state: Option<bool>, state: Option<OwnedValue>) -> ActionInfo {
    ActionInfo { enabled, param: param.into(), toggle_type: toggle_type.into(), toggle_state, state }
}

/// The action states as DescribeAll gives them for Calculator-like actions:
/// the `app` and `win` groups answered; `unity` is never described (F3).
fn states() -> ActionStates {
    let actions = HashMap::from([
        ("win.mode".into(), info(true, "s", "radio", Some(true), Some(ov("basic")))),
        ("win.zoom".into(), info(true, "i", "", None, Some(ov(2i32)))),
        ("win.sci".into(), info(true, "b", "checkmark", Some(false), Some(ov(false)))),
        ("win.grid".into(), info(true, "", "checkmark", Some(true), Some(ov(true)))),
        ("win.go".into(), info(false, "s", "", None, None)),
        ("win.open".into(), info(true, "s", "", None, None)),
        ("app.theme".into(), info(true, "s", "radio", Some(true), Some(ov("dark")))),
    ]);
    ActionStates { actions, described: vec!["app", "win"] }
}

fn read(label: &str, action: &str, target: Option<OwnedValue>) -> crate::model::MenuItem {
    gmenu_item_to_menuitem(&entry(label, action, target), &states()).unwrap()
}

fn shown(mi: &crate::model::MenuItem) -> (&str, &str, &str, Option<bool>, bool) {
    (mi.id.as_str(), mi.action.as_str(), mi.toggle_type.as_str(), mi.toggle_state, mi.enabled)
}

#[test]
fn radios_get_an_id_per_target_and_are_on_only_for_the_state() {
    assert_eq!(shown(&read("Basic", "win.mode", Some(ov("basic")))), ("g:win.mode::basic", "win.mode", "radio", Some(true), true));
    assert_eq!(shown(&read("Advanced", "win.mode", Some(ov("advanced")))), ("g:win.mode::advanced", "win.mode", "radio", Some(false), true));
    // An empty string is a target too.
    assert_eq!(shown(&read("None", "win.mode", Some(ov("")))), ("g:win.mode::", "win.mode", "radio", Some(false), true));
    // A target with "::" in it: action names have no ':', so the first
    // "::" still splits.
    assert_eq!(read("Odd", "win.mode", Some(ov("a::b"))).id, "g:win.mode::a::b");
}

#[test]
fn targets_of_other_types_are_compared_as_values() {
    // The id carries the type (RB-6): GTK's `::` is a string target.
    assert_eq!(shown(&read("Zoom 2", "win.zoom", Some(ov(2i32)))), ("g:win.zoom(int32 2)", "win.zoom", "radio", Some(true), true));
    assert_eq!(shown(&read("Zoom 3", "win.zoom", Some(ov(3i32)))), ("g:win.zoom(int32 3)", "win.zoom", "radio", Some(false), true));
    // A boolean state with a target is a radio, as in GTK, not a checkmark.
    assert_eq!(shown(&read("Off", "win.sci", Some(ov(false)))), ("g:win.sci(boolean false)", "win.sci", "radio", Some(true), true));
    assert_eq!(shown(&read("On", "win.sci", Some(ov(true)))), ("g:win.sci(boolean true)", "win.sci", "radio", Some(false), true));
    // The same text in another type is not the state: '2' is no int32 2.
    // Nor is it a parameter the action takes: shown disabled, as GTK does,
    // under an id of its own.
    assert_eq!(shown(&read("Text 2", "win.zoom", Some(ov("2")))), ("g:win.zoom::2", "win.zoom", "radio", Some(false), false));
    // An unsigned 2 is not an int32 2 either.
    assert_eq!(shown(&read("U 2", "win.zoom", Some(ov(2u32)))), ("g:win.zoom(uint32 2)", "win.zoom", "radio", Some(false), false));
}

#[test]
fn a_target_that_does_not_fit_the_action_is_shown_disabled() {
    // A target on an action without a parameter.
    assert_eq!(shown(&read("Grid On", "win.grid", Some(ov("on")))), ("g:win.grid::on", "win.grid", "radio", Some(false), false));
    // A target of another type than the parameter's.
    assert_eq!(shown(&read("Zoom Big", "win.zoom", Some(ov("big")))), ("g:win.zoom::big", "win.zoom", "radio", Some(false), false));
    assert_eq!(shown(&read("Mode 1", "win.mode", Some(ov(1i32)))), ("g:win.mode(int32 1)", "win.mode", "radio", Some(false), false));
    // A target of the parameter's type, stateless: enabled, no toggle.
    assert_eq!(shown(&read("Open", "win.open", Some(ov("home")))), ("g:win.open::home", "win.open", "", None, true));
}

#[test]
fn a_target_without_a_state_has_no_toggle() {
    // A stateless action with a parameter: a plain item that passes it.
    assert_eq!(shown(&read("Go", "win.go", Some(ov("home")))), ("g:win.go::home", "win.go", "", None, false));
    // An action its group's DescribeAll did not list: not exported, so
    // shown disabled, as GTK does.
    assert_eq!(shown(&read("Gone", "win.gone", Some(ov("x")))), ("g:win.gone::x", "win.gone", "", None, false));
    assert_eq!(shown(&read("Gone", "app.gone", Some(ov(1i32)))), ("g:app.gone(int32 1)", "app.gone", "", None, false));
    // A group that did not answer, or no states read at all: unknown, so
    // enabled, as before.
    assert_eq!(shown(&read("Unity", "unity.x", Some(ov("x")))), ("g:unity.x::x", "unity.x", "", None, true));
    let none = gmenu_item_to_menuitem(&entry("Basic", "win.mode", Some(ov("basic"))), &ActionStates::default()).unwrap();
    assert_eq!(shown(&none), ("g:win.mode::basic", "win.mode", "", None, true));
    let zoom = gmenu_item_to_menuitem(&entry("Zoom", "win.zoom", Some(ov(2i32))), &ActionStates::default()).unwrap();
    assert_eq!(shown(&zoom), ("g:win.zoom(int32 2)", "win.zoom", "", None, true));
}

#[test]
fn a_target_snake_cannot_pass_on_makes_the_item_disabled_and_unrunnable() {
    for target in [ov((1u32, 2u32)), ov(vec!["a"]), ov(f64::NAN)] {
        let mi = read("Pair", "win.mode", Some(target));
        assert_eq!(shown(&mi), ("", "", "", None, false), "{mi:?}");
        assert_eq!(mi.label, "Pair");
    }
}

#[test]
fn items_without_a_target_are_read_as_before() {
    // A boolean state: a checkmark.
    assert_eq!(shown(&read("Grid", "win.grid", None)), ("g:win.grid", "win.grid", "checkmark", Some(true), true));
    // A string state without a target: a radio on when non-empty, as
    // GMenuModel items always had it.
    assert_eq!(shown(&read("Theme", "app.theme", None)), ("g:app.theme", "app.theme", "radio", Some(true), true));
    // Disabled and stateless.
    assert_eq!(shown(&read("Go", "win.go", None)), ("g:win.go", "win.go", "", None, false));
    // No action: no id, enabled, whatever the target.
    assert_eq!(shown(&read("Label", "", None)), ("", "", "", None, true));
    assert_eq!(shown(&read("Label", "", Some(ov("x")))), ("", "", "", None, true));
}

#[test]
fn a_submenu_with_no_label_is_kept_untitled_and_a_leaf_with_none_is_dropped() {
    let without_label = |mut e: HashMap<String, OwnedValue>| {
        e.remove("label");
        e
    };
    let sub = |label: Option<OwnedValue>| {
        let mut e = HashMap::from([(":submenu".to_string(), ov((7u32, 0u32)))]);
        if let Some(l) = label {
            e.insert("label".into(), l);
        }
        gmenu_item_to_menuitem(&e, &states())
    };
    // The gtk4-menus module's untitled menu (F1): no label, or one that is
    // not a string, reads as an empty label for the frame's untitled rule.
    for label in [None, Some(ov(3i32)), Some(ov(""))] {
        let mi = sub(label.as_ref().map(|l| l.try_clone().unwrap())).unwrap();
        assert_eq!((mi.label.as_str(), mi.item_type.as_str(), mi.id.as_str(), mi.submenu_id.as_str()), ("", "submenu", "g:7", "g:7"), "{label:?}");
    }
    assert_eq!(sub(Some(ov("_Document"))).unwrap().label, "Document");

    // A leaf with no (string) label has nothing to show, with or without
    // an action or a target.
    for e in [
        without_label(entry("x", "win.open", None)),
        without_label(entry("x", "win.mode", Some(ov("basic")))),
        without_label(entry("x", "", None)),
        HashMap::from([("label".to_string(), ov(1i32)), ("action".to_string(), ov("win.open"))]),
    ] {
        assert!(gmenu_item_to_menuitem(&e, &states()).is_none(), "{e:?}");
    }
    // An empty label is still a label, as before.
    assert_eq!(shown(&read("", "win.open", None)), ("g:win.open", "win.open", "", None, true));
}
