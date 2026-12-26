//! The primary menus `primary_menu` tests (gtk4-inject-r4 H) and how
//! each source gives them to the frame: the harvest of a window whose
//! primary menu button shows the menu, and the gtk4-menus module's
//! export of it, marked `app`. Fixtures: the primary menus of Help (Yelp
//! 49, `yelp-window.ui`), Calculator (`math-window.ui`) and Image Viewer
//! (Loupe), as the installed binaries on devpc hold them (labels,
//! actions, targets and sections; a section of custom widgets only,
//! Yelp's zoom controls and Loupe's Rotate, has no item and is left
//! out).

use std::collections::HashMap;

use super::*;
use crate::gmenu::Marker;
use crate::resolve::exported::marked_menus;
use crate::menu::wire::Origin;
use crate::model::MenuItem;
use crate::resolve::harvested::Harvested;
use zbus::zvariant::{OwnedValue, Value};

/// (label, action, target) items, by section.
pub(super) type Spec = &'static [&'static [(&'static str, &'static str, Option<&'static str>)]];

pub(super) const YELP: Spec = &[
    &[
        ("New Window", "win.yelp-window-new", None),
        ("Find in Page…", "win.yelp-window-find", None),
        ("Print…", "win.yelp-view-print", None),
    ],
    &[
        ("Previous Page", "win.yelp-view-go-previous", None),
        ("Next Page", "win.yelp-view-go-next", None),
    ],
    &[("All Help", "win.yelp-window-go-all", None)],
    &[("About Help", "win.yelp-show-about-dialog", None)],
];

pub(super) const CALCULATOR: Spec = &[
    &[("_New Window", "app.new-window", None)],
    &[("_Clear History", "win.clear", None)],
    &[
        ("_Automatic", "win.number-format", Some("automatic")),
        ("_Fixed", "win.number-format", Some("fixed")),
        ("_Scientific", "win.number-format", Some("scientific")),
        ("_Engineering", "win.number-format", Some("engineering")),
    ],
    &[
        ("_Preferences", "win.preferences", None),
        ("_Keyboard Shortcuts", "app.shortcuts", None),
        ("_Help", "app.help", None),
        ("A_bout Calculator", "app.about", None),
    ],
];

pub(super) const LOUPE: Spec = &[
    &[
        ("_New Window", "app.new-window", None),
        ("_Open…", "win.open", None),
    ],
    &[
        ("_Open With…", "win.open-with", None),
        ("_Print…", "win.print", None),
    ],
    &[
        ("_Set as Background…", "win.set-background", None),
        ("_Delete", "win.trash", None),
    ],
    &[
        ("_Help", "app.help", None),
        ("_Keyboard Shortcuts", "app.shortcuts", None),
        ("_About Image Viewer", "win.about", None),
    ],
];

/// Text Editor's (`editor-window.ui`): sections mixing roles, which
/// `split` places item by item. Its Discard Changes… has a typed target
/// (`type="b"`), which the harvest leaves out (`harvested::leaf`): left
/// out here too.
pub(super) const TEXT_EDITOR: Spec = &[
    &[("_New Window", "app.new-window", None)],
    &[("_Save", "page.save", None), ("Save _As…", "page.save-as", None)],
    &[("_Find/Replace…", "page.begin-search", None), ("_Print…", "page.print", None)],
    &[("Fullscreen", "win.fullscreen", None), ("Leave Fullscreen", "win.unfullscreen", None)],
    &[
        ("P_references", "win.show-preferences", None),
        ("_Keyboard Shortcuts", "app.shortcuts", None),
        ("A_bout Text Editor", "app.about", None),
    ],
];

/// The `.ui` of a window whose header bar's primary menu button shows
/// `spec` (`extra`: more `.ui` objects).
pub(super) fn primary_ui(spec: Spec, extra: &str) -> String {
    let body: String = spec
        .iter()
        .map(|items| {
            let items: String = items
                .iter()
                .map(|(l, a, t)| {
                    let target = t.map(|t| format!("<attribute name=\"target\">{t}</attribute>")).unwrap_or_default();
                    format!("<item><attribute name=\"label\">{l}</attribute><attribute name=\"action\">{a}</attribute>{target}</item>")
                })
                .collect();
            format!("<section>{items}</section>")
        })
        .collect();
    let button = "<child type=\"end\"><object class=\"GtkMenuButton\"><property name=\"menu-model\">primary_menu</property><property name=\"primary\">true</property></object></child>";
    ui(&format!(
        "<menu id=\"primary_menu\">{body}</menu>{extra}<template class=\"AppWindow\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwHeaderBar\">{button}</object></child></template>"
    ))
}

/// The harvest's source menus for `spec` as the app's primary menu.
pub(super) fn harvested(spec: Spec) -> Vec<Item> {
    let d = draft(&primary_ui(spec, ""));
    assert!(
        d.menus.iter().any(|m| m.primary),
        "the harvest saw no primary menu: {:?}",
        d.menus
    );
    Harvested::from_draft(&d).menus
}

/// What the gtk4-menus module exports for `spec`: one top-level menu
/// labelled `label`, marked `app` (`marked`), its sections set apart.
pub(super) fn exported(spec: Spec, label: &str, marked: bool) -> Vec<Item> {
    let mut children = vec![];
    for (i, items) in spec.iter().enumerate() {
        if i > 0 {
            children.push(MenuItem {
                item_type: "separator".into(),
                ..MenuItem::default()
            });
        }
        for (l, a, t) in items.iter() {
            let id = match t {
                Some(t) => format!("g:{a}::{t}"),
                None => format!("g:{a}"),
            };
            let toggle = if t.is_some() { "radio" } else { "" };
            children.push(MenuItem {
                id,
                label: (*l).into(),
                item_type: "item".into(),
                enabled: true,
                action: (*a).into(),
                toggle_type: toggle.into(),
                ..MenuItem::default()
            });
        }
    }
    let top = MenuItem {
        label: label.into(),
        item_type: "submenu".into(),
        enabled: true,
        children,
        ..MenuItem::default()
    };
    let ov = |s: &str| OwnedValue::try_from(Value::from(s)).unwrap();
    let mut attrs = HashMap::from([("x-efny-source".to_string(), ov("gtk4-menus 0.1.0"))]);
    if marked {
        attrs.insert("x-efny-role".into(), ov("app"));
    }
    marked_menus(&[(top, Marker::of(&attrs))], Origin::GMenu)
}

pub(super) fn frame_of(name: &str, menus: Vec<Item>) -> Frame {
    frame::build(&FrameInput {
        app_name: name.into(),
        menus,
        ..FrameInput::default()
    })
}

pub(super) fn menu_labels(f: &Frame, key: &str) -> Vec<String> {
    let m = f
        .menus
        .iter()
        .find(|m| m.key == key)
        .unwrap_or_else(|| panic!("no {key} in {:?}", f.keys()));
    m.items
        .iter()
        .map(|i| match &i.kind {
            Kind::Separator => "—".into(),
            Kind::Builtin(b) => format!("[{b}]"),
            // GMenu labels keep their mnemonics; the harvest strips them.
            _ => crate::model::strip_mnemonic(&i.label).to_string(),
        })
        .collect()
}

/// AppName's items before the shell's builtins.
pub(super) fn app_items(f: &Frame) -> Vec<String> {
    menu_labels(f, "app")
        .into_iter()
        .take_while(|l| l != "[hide-app]")
        .filter(|l| l != "—")
        .collect()
}

pub(super) fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Every frame menu as labels.
pub(super) fn shape(f: &Frame) -> Vec<(String, Vec<String>)> {
    f.menus
        .iter()
        .map(|m| (m.key.clone(), menu_labels(f, &m.key)))
        .collect()
}
