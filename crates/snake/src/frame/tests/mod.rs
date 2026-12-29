mod app_menu;
mod convention;
mod curated;
mod dedupe;
mod help;
mod loose;
mod main_menu;
mod marks;
mod no_loss;
mod order;
mod own_slots;
mod quit;
mod roles;
mod rule1_items;
mod rule1_lazy;
mod rule1_unchanged;
mod separators;
mod shortcuts;
mod tags;
mod twins;
mod untitled;
mod untitled_rule1;
mod untitled_sweep;
mod verbs;
mod votes;

use super::{build, Frame, FrameInput};
use crate::menu::avail::Exported;
use crate::menu::{Item, Kind, Source};

/// A GMenuModel item run by `action`.
fn gm(label: &str, action: &str) -> Item {
    Item::item(label).with_source(Source::GMenu {
        action: action.into(),
        target: None,
    })
}

/// A dbusmenu item.
fn dm(label: &str, id: i32) -> Item {
    Item::item(label).with_source(Source::Dbusmenu { id })
}

/// A curated keystroke item.
fn keys(label: &str, accel: &str) -> Item {
    Item::keys(label, accel)
}

fn sep() -> Item {
    Item::separator()
}

fn menu(label: &str, children: Vec<Item>) -> Item {
    Item::submenu(label, children)
}

fn frame(menus: Vec<Item>) -> Frame {
    build(&FrameInput {
        app_name: "Foo".into(),
        menus,
        layout: vec![],
        homepage: None,
        ..FrameInput::default()
    })
}

/// A frame menu as labels: "—" for separators, "[name]" for builtins.
fn labels(frame: &Frame, key: &str) -> Vec<String> {
    let menu = frame.menu(&format!("k:{key}")).unwrap_or_else(|| panic!("no menu {key} in {:?}", frame.keys()));
    menu.items.iter().map(show).collect()
}

fn show(item: &Item) -> String {
    match &item.kind {
        Kind::Separator => "—".into(),
        Kind::Builtin(name) => format!("[{name}]"),
        _ => item.label.clone(),
    }
}

/// The item labelled `label` in frame menu `key`.
fn find<'a>(frame: &'a Frame, key: &str, label: &str) -> &'a Item {
    frame
        .menu(&format!("k:{key}"))
        .unwrap()
        .items
        .iter()
        .find(|i| i.label == label)
        .unwrap_or_else(|| panic!("no {label} in {key}: {:?}", labels(frame, key)))
}

/// Every label anywhere in the frame, with its menu's key.
fn everywhere(frame: &Frame) -> Vec<(String, String)> {
    frame
        .menus
        .iter()
        .flat_map(|m| m.items.iter().map(move |i| (m.key.clone(), show(i))))
        .collect()
}

fn render_ids(frame: &Frame, key: &str) -> Vec<String> {
    frame
        .render(&format!("k:{key}"), &Exported)
        .unwrap()
        .into_iter()
        .map(|mi| mi.id)
        .collect()
}
