//! L1's items take the app's keys by their action from every source
//! (`crate::accels`), not only from dialog titles.

use std::sync::Arc;

use super::*;
use crate::accels::{ActionRef, AppKeys, Inputs};

fn keyed(actions: &[&str], inputs: Inputs) -> LayoutInput {
    let mut i = input(listed(actions), vec![], vec![]);
    i.keys = Some(Arc::new(AppKeys::new(inputs)));
    i
}

#[test]
fn table_binding_and_attribute_keys_reach_l1_items() {
    let inputs = Inputs {
        table: vec![(ActionRef::plain("win.undo"), "<Primary>z".into())],
        bindings: vec![(ActionRef::plain("doc.find"), "<Ctrl>F|slash".into())],
        attributes: vec![(
            ActionRef::plain("win.close-current-page"),
            "<control>w".into(),
        )],
        ..Default::default()
    };
    let i = keyed(
        &[
            "win.undo",
            "doc.find",
            "win.close-current-page",
            "window.close",
        ],
        inputs,
    );
    let undo = item(&i, "Undo");
    assert_eq!(
        (undo.accel.as_str(), &undo.sources[..]),
        ("<Primary>z", &[atspi("win.undo"), keys("<Primary>z")][..])
    );
    assert_eq!(item(&i, "Find…").accel, "<Primary>f");
    // Close Tab keeps <Primary>w (Close Window holds its own place).
    assert_eq!(item(&i, "Close Tab").accel, "<Primary>w");
    assert_eq!(item(&i, "Close Window").accel, "");
}

#[test]
fn an_l1_items_key_follows_the_conflict_rules() {
    // The binding's key is another action's attribute too: none.
    let inputs = Inputs {
        bindings: vec![(ActionRef::plain("win.redo"), "<Ctrl>y".into())],
        attributes: vec![(ActionRef::plain("win.other"), "<control>y".into())],
        ..Default::default()
    };
    let redo = item(&keyed(&["win.redo"], inputs), "Redo");
    assert_eq!(redo.accel, "");
    // The standard keystroke stays a fallback source only (R2-1).
    assert_eq!(redo.sources, [atspi("win.redo"), keys("<Primary><Shift>z")]);
}

#[test]
fn keystroke_only_items_take_a_title_key_only_under_the_title_rules() {
    // Find has no action here: placed by its title's key, unless another
    // title lists that key too.
    let alone = input(vec![], accel_shortcuts(&[("Find", "<ctrl>f")]), vec![]);
    assert_eq!(item(&alone, "Find…").sources, [keys("<Primary>f")]);
    let shared = input(
        vec![],
        accel_shortcuts(&[("Find", "<ctrl>f"), ("Search", "<ctrl>f")]),
        vec![],
    );
    assert!(
        !layout(&shared)
            .iter()
            .any(|(_, items)| items.iter().any(|l| l == "Find…")),
        "{:?}",
        layout(&shared)
    );
}
