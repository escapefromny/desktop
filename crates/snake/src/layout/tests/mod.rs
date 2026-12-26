mod apps;
pub(crate) mod fixtures;
mod close;
mod frame;
mod keys;
mod rules;
mod table;

use super::{place, LayoutInput, Shortcut, WindowAction};
use crate::menu::{Item, Source};

/// Actions listed on `node`.
fn on(node: &str, names: &[&str]) -> Vec<WindowAction> {
    names
        .iter()
        .map(|n| WindowAction {
            name: (*n).into(),
            node: Some(node.into()),
        })
        .collect()
}

/// Actions with no node tag.
fn listed(names: &[&str]) -> Vec<WindowAction> {
    names
        .iter()
        .map(|n| WindowAction {
            name: (*n).into(),
            node: None,
        })
        .collect()
}

fn accel_shortcuts(items: &[(&str, &str)]) -> Vec<Shortcut> {
    items.iter().map(|(t, a)| shortcut(t, a, "")).collect()
}

fn mixed_shortcuts(items: &[(&str, &str, &str)]) -> Vec<Shortcut> {
    items.iter().map(|(t, a, n)| shortcut(t, a, n)).collect()
}

fn shortcut(title: &str, accel: &str, action: &str) -> Shortcut {
    Shortcut {
        title: title.into(),
        accel: (!accel.is_empty()).then(|| accel.into()),
        action: (!action.is_empty()).then(|| action.into()),
    }
}

fn input(actions: Vec<WindowAction>, shortcuts: Vec<Shortcut>, placed: Vec<Item>) -> LayoutInput {
    LayoutInput {
        actions,
        shortcuts,
        placed,
        keys: None,
    }
}

/// The layout as `(menu, [labels])`.
fn layout(input: &LayoutInput) -> Vec<(String, Vec<String>)> {
    place(input)
        .iter()
        .map(|m| (m.label.clone(), m.children.iter().map(|i| i.label.clone()).collect()))
        .collect()
}

/// The placed item labelled `label`, in any menu.
fn item(input: &LayoutInput, label: &str) -> Item {
    place(input)
        .into_iter()
        .flat_map(|m| m.children)
        .find(|i| i.label == label)
        .unwrap_or_else(|| panic!("{label} not placed: {:?}", layout(input)))
}

/// Every action name any placed item runs.
fn placed_actions(input: &LayoutInput) -> Vec<String> {
    place(input)
        .into_iter()
        .flat_map(|m| m.children)
        .filter_map(|i| i.action_name().map(String::from))
        .collect()
}

fn atspi(name: &str) -> Source {
    Source::AtspiAction { name: name.into() }
}

fn keys(accel: &str) -> Source {
    Source::Keys { accel: accel.into() }
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_string()).collect()
}

fn text_editor() -> LayoutInput {
    let mut actions = on("frame", fixtures::TEXT_EDITOR_FRAME);
    actions.extend(on("text-view", fixtures::TEXT_EDITOR_TEXT_VIEW));
    input(actions, accel_shortcuts(fixtures::TEXT_EDITOR_SHORTCUTS), vec![])
}

fn loupe(image: bool) -> LayoutInput {
    let mut actions = on("frame", fixtures::LOUPE_FRAME);
    actions.extend(on("LpImageWindow", fixtures::LOUPE_CHILD));
    if image {
        actions.extend(on("LpImageWindow", fixtures::LOUPE_CHILD_IMAGE));
    }
    input(actions, mixed_shortcuts(fixtures::LOUPE_SHORTCUTS), vec![])
}

fn papers(document: bool) -> LayoutInput {
    let mut actions = on("frame", fixtures::PAPERS_FRAME);
    if document {
        actions.extend(on("frame", fixtures::PAPERS_DOC));
    }
    input(actions, mixed_shortcuts(fixtures::PAPERS_SHORTCUTS), vec![])
}
