//! Keyboard Shortcuts (Brandon's ruling, R2-2): no frame item of its own;
//! the app's item appears in Help when the app has it, run by its action
//! and never by a keystroke.

use super::*;
use crate::actions::standard::standard_menus;
use crate::actions::ActionTable;
use crate::frame::keys::{baseline_of, dedupe_match, Baseline, SHORTCUTS};
use crate::gmenu::ActionDesc;
use crate::layout::{place, LayoutInput, Shortcut, WindowAction};

#[test]
fn the_frame_has_no_shortcuts_item_of_its_own() {
    assert_eq!(baseline_of(SHORTCUTS), Baseline::None);
    let f = frame(vec![menu("Tools", vec![gm("Frob", "win.frob")])]);
    assert!(
        everywhere(&f)
            .iter()
            .all(|(_, l)| l != "Keyboard Shortcuts"),
        "{:?}",
        everywhere(&f)
    );
    // Ctrl+? alone does not make an item Keyboard Shortcuts any more.
    assert_eq!(
        dedupe_match(&keys("Cheat Sheet", "<Primary>question")),
        None
    );
}

#[test]
fn the_apps_shortcuts_action_lands_in_help_run_by_that_action_only() {
    for action in [
        "app.shortcuts",
        "win.show-help-overlay",
        "app.show-help-overlay",
        "win.show-shortcuts",
    ] {
        let f = frame(vec![menu(
            "Misc",
            vec![gm("Shortcuts", action), gm("Frob", "win.frob")],
        )]);
        assert_eq!(labels(&f, "help")[..2], ["Shortcuts", "Help"], "{action}");
        let item = find(&f, "help", "Shortcuts");
        assert_eq!(
            item.sources,
            [Source::GMenu {
                action: action.into(),
                target: None,
            }],
            "{action}"
        );
        assert_eq!(item.accel, "", "{action}");
        assert_eq!(render_ids(&f, "help")[0], format!("g:{action}"));
    }
}

#[test]
fn a_keystroke_the_app_item_carries_is_dropped_but_its_own_accel_is_shown() {
    // A harvested item: the app's action, its own accelerator from the
    // .ui, and that accelerator kept as a fallback source by the harvest.
    let harvested = Item::item("Keyboard Shortcuts")
        .with_source(Source::GtkAction {
            name: "app.shortcuts".into(),
            target: None,
        })
        .with_accel("<Primary>question")
        .with_source(Source::Keys {
            accel: "<Primary>question".into(),
        });
    let f = frame(vec![menu("Example", vec![harvested])]);
    let item = find(&f, "help", "Keyboard Shortcuts");
    assert_eq!(
        item.sources,
        [Source::GtkAction {
            name: "app.shortcuts".into(),
            target: None
        }]
    );
    assert_eq!(
        item.accel, "<Primary>question",
        "the app's own accelerator is shown"
    );
    // With the action missing the item greys out instead of sending Ctrl+?.
    let mi = &f.render("k:help", &Exported).unwrap()[0];
    assert_eq!((mi.id.as_str(), mi.enabled), ("", false));
}

#[test]
fn an_app_item_with_no_action_is_the_apps_own_and_stays() {
    // A curated keystroke item and a dbusmenu item are the app's own ways
    // to run it: kept, in Help, as they are.
    let f = frame(vec![menu(
        "Help",
        vec![keys("Keyboard Shortcuts", "<Primary>F1")],
    )]);
    assert_eq!(
        find(&f, "help", "Keyboard Shortcuts").sources,
        [Source::Keys {
            accel: "<Primary>F1".into()
        }]
    );
    let f = frame(vec![menu("Help", vec![dm("Keyboard Shortcuts", 7)])]);
    assert_eq!(
        find(&f, "help", "Keyboard Shortcuts").sources,
        [Source::Dbusmenu { id: 7 }]
    );
}

#[test]
fn the_name_table_item_has_no_keystroke() {
    let desc = ActionDesc {
        enabled: true,
        param: String::new(),
        state: None,
    };
    let table = ActionTable(
        [("win.show-help-overlay".to_string(), desc)]
            .into_iter()
            .collect(),
    );
    let menus = standard_menus(&table);
    let item = &menus[0].children[0];
    assert_eq!(item.label, "Keyboard Shortcuts");
    assert_eq!(
        item.sources,
        [Source::GtkAction {
            name: "win.show-help-overlay".into(),
            target: None
        }]
    );
    assert_eq!(item.accel, "");
}

fn layout_input(actions: &[&str], shortcuts: Vec<Shortcut>) -> LayoutInput {
    LayoutInput {
        actions: actions
            .iter()
            .map(|n| WindowAction {
                name: (*n).into(),
                node: None,
            })
            .collect(),
        shortcuts,
        placed: vec![],
        keys: None,
    }
}

fn help_items(input: &LayoutInput) -> Vec<Item> {
    place(input)
        .into_iter()
        .filter(|m| m.label == "Help")
        .flat_map(|m| m.children)
        .collect()
}

#[test]
fn l1_places_it_only_with_the_listed_action_and_no_keystroke() {
    let title = || {
        vec![Shortcut {
            title: "Show Keyboard Shortcuts".into(),
            accel: Some("<ctrl>question".into()),
            action: None,
        }]
    };
    // A shortcuts title alone (Text Editor) places nothing.
    assert!(help_items(&layout_input(&[], title()))
        .iter()
        .all(|i| i.label != "Keyboard Shortcuts"));
    // The listed action: run by it alone, showing the app's own key.
    let items = help_items(&layout_input(&["win.show-help-overlay"], title()));
    let item = items
        .iter()
        .find(|i| i.label == "Keyboard Shortcuts")
        .expect("placed");
    assert_eq!(
        item.sources,
        [Source::AtspiAction {
            name: "win.show-help-overlay".into()
        }]
    );
    assert_eq!(item.accel, "<Primary>question");
    // No title: no accelerator, still no keystroke.
    let items = help_items(&layout_input(&["win.show-help-overlay"], vec![]));
    let item = items
        .iter()
        .find(|i| i.label == "Keyboard Shortcuts")
        .expect("placed");
    assert_eq!((item.sources.len(), item.accel.as_str()), (1, ""));
}
