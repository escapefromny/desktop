//! Unit tests for menu resolution's pure parts: the harvest and GTK3
//! conversions, step 4's layout and when it applies, and availability.

mod activate;
mod avail;
mod gtk3;
mod harvested;
mod layout;
mod b1_11;
mod b1_11_editor;
mod b1_11_installed;
mod nautilus;
mod primary_fixtures;
mod primary_menu;
mod primary_nested;
mod primary_submenus;
mod split;
mod split_apps;
mod untitled_papers;
mod untitled_sources;
mod placements;
mod placements_rule1;

use std::collections::BTreeSet;

use crate::frame::{self, Frame, FrameInput};
use crate::harvest::model::{BinaryIdentity, Provenance, ResourceOrigin};
use crate::harvest::scan::{ScanResult, UiDoc};
use crate::harvest::{build_draft, AppDraft};
use crate::menu::{Item, Kind, Source};

/// A draft from one `.ui` document.
pub(super) fn draft(ui: &str) -> AppDraft {
    let provenance = Provenance {
        file: "/usr/bin/example".into(),
        origin: ResourceOrigin::Inline { offset: 0 },
    };
    let identity = BinaryIdentity { path: "/usr/bin/example".into(), mtime_secs: 0, mtime_nanos: 0, size: 1, build_id: None };
    let docs = vec![UiDoc { provenance, text: ui.into() }];
    let mut scan = ScanResult::default();
    scan.docs = docs;
    build_draft(identity, scan)
}

/// A draft from several `.ui` documents, each a resource of the binary's
/// `.gresource.app` section.
pub(super) fn draft_of(docs: &[(&str, String)]) -> AppDraft {
    let identity = BinaryIdentity { path: "/usr/bin/example".into(), mtime_secs: 0, mtime_nanos: 0, size: 1, build_id: None };
    let mut scan = ScanResult::default();
    scan.docs = docs
        .iter()
        .map(|(resource, text)| UiDoc {
            provenance: Provenance {
                file: "/usr/bin/example".into(),
                origin: ResourceOrigin::ElfSection { section: ".gresource.app".into(), resource: resource.to_string() },
            },
            text: text.clone(),
        })
        .collect();
    build_draft(identity, scan)
}

/// `<interface>` around `body`.
pub(super) fn ui(body: &str) -> String {
    format!("<?xml version=\"1.0\"?>\n<interface>\n{body}\n</interface>")
}

/// A `<menu>` with one section of (label, action) items.
pub(super) fn menu(id: &str, items: &[(&str, &str)]) -> String {
    let items: String = items
        .iter()
        .map(|(l, a)| format!("<item><attribute name=\"label\">{l}</attribute><attribute name=\"action\">{a}</attribute></item>"))
        .collect();
    format!("<menu id=\"{id}\"><section>{items}</section></menu>")
}

pub(super) fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|s| s.to_string()).collect()
}

pub(super) fn atspi(name: &str) -> Source {
    Source::AtspiAction { name: name.into() }
}

pub(super) fn gtk(name: &str) -> Source {
    Source::GtkAction { name: name.into(), target: None }
}

pub(super) fn keys(accel: &str) -> Source {
    Source::Keys { accel: accel.into() }
}

/// Labels of `items`, "—" for separators.
pub(super) fn labels(items: &[Item]) -> Vec<String> {
    items.iter().map(|i| if i.kind == Kind::Separator { "—".into() } else { i.label.clone() }).collect()
}

pub(super) fn framed(menus: Vec<Item>, layout: Vec<Item>) -> Frame {
    frame::build(&FrameInput { app_name: "Example".into(), menus, layout, homepage: None, ..FrameInput::default() })
}

/// The leaf labelled `label` anywhere in the frame.
pub(super) fn find<'a>(f: &'a Frame, label: &str) -> &'a Item {
    fn walk<'a>(items: &'a [Item], label: &str) -> Option<&'a Item> {
        items.iter().find_map(|i| if i.is_leaf() && i.label == label { Some(i) } else { walk(&i.children, label) })
    }
    f.menus.iter().find_map(|m| walk(&m.items, label)).unwrap_or_else(|| panic!("no {label} in the frame"))
}
