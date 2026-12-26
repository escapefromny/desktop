//! GtkBuilder `<menu>` definitions → [`MenuDraft`]s.
//!
//! Supports `<item>`, `<section>`, `<submenu>`, `<attribute name=...>`
//! (with `translatable`, `context` and `type`), and `<link name="section">`
//! / `<link name="submenu">` inside an item. Only what the `.ui` defines
//! is taken; nothing is invented.

use super::model::{Label, MenuDraft, MenuEntry, MenuGroup, MenuItemDraft, Provenance, Target};
use super::xml::Element;

/// GtkBuilder's boolean spellings.
pub fn parse_bool(s: &str) -> bool {
    matches!(s.trim().to_ascii_lowercase().as_str(), "yes" | "true" | "1" | "y" | "t")
}

/// A `<property>` or `<attribute>` element's text as a [`Label`].
pub fn label_of(el: &Element) -> Label {
    Label {
        text: el.text(),
        translatable: el.attr("translatable").is_some_and(parse_bool),
        context: el.attr("context").map(str::to_string),
    }
}

/// Deepest menu nesting kept. Real menus nest a few levels; the cache's
/// JSON reader stops at 128 levels, which is about 40 menu levels.
pub const MAX_MENU_DEPTH: usize = 16;

/// Every `<menu>` in the document, in document order.
#[allow(dead_code)] // API for later items (and the tests); the harvest uses menus_checked.
pub fn menus(root: &Element, provenance: &Provenance) -> Vec<MenuDraft> {
    menus_checked(root, provenance, &mut Vec::new())
}

/// [`menus`], with a warning for each menu nested deeper than
/// [`MAX_MENU_DEPTH`] (its deeper entries are dropped).
pub fn menus_checked(root: &Element, provenance: &Provenance, warnings: &mut Vec<String>) -> Vec<MenuDraft> {
    let mut all: Vec<&Element> = vec![root];
    all.extend(root.descendants());
    all.into_iter()
        .filter(|e| e.name == "menu")
        .map(|m| {
            let id = m.attr("id").unwrap_or_default().to_string();
            let mut cut = false;
            let entries = entries(m, 0, &mut cut);
            if cut {
                warnings.push(format!(
                    "{}: menu {id:?} nests deeper than {MAX_MENU_DEPTH} levels; the deeper entries are dropped",
                    provenance.describe()
                ));
            }
            MenuDraft { id, provenance: provenance.clone(), entries, shown_in_bar: false, primary: false }
        })
        .collect()
}

/// The items, sections and submenus directly inside `el`, which is at
/// nesting `depth`. Beyond [`MAX_MENU_DEPTH`] there are none, and `cut`
/// records that some were dropped.
fn entries(el: &Element, depth: usize, cut: &mut bool) -> Vec<MenuEntry> {
    let kids = el.elements().filter(|c| matches!(c.name.as_str(), "item" | "section" | "submenu"));
    if depth >= MAX_MENU_DEPTH {
        *cut |= kids.count() > 0;
        return Vec::new();
    }
    kids.map(|c| match c.name.as_str() {
        "item" => item(c, depth, cut),
        "section" => MenuEntry::Section(group(c, depth, cut)),
        _ => MenuEntry::Submenu(group(c, depth, cut)),
    })
    .collect()
}

fn attributes(el: &Element) -> impl Iterator<Item = (&str, &Element)> {
    el.elements().filter(|c| c.name == "attribute").filter_map(|c| c.attr("name").map(|n| (n, c)))
}

fn group(el: &Element, depth: usize, cut: &mut bool) -> MenuGroup {
    let mut g = MenuGroup { entries: entries(el, depth + 1, cut), ..Default::default() };
    for (name, a) in attributes(el) {
        match name {
            "label" => g.label = Some(label_of(a)),
            "display-hint" => g.display_hint = Some(a.text()),
            _ => g.attributes.push((name.to_string(), a.text())),
        }
    }
    g
}

fn item(el: &Element, depth: usize, cut: &mut bool) -> MenuEntry {
    let mut it = MenuItemDraft::default();
    for (name, a) in attributes(el) {
        let text = a.text();
        match name {
            "label" => it.label = Some(label_of(a)),
            "action" => it.action = Some(text),
            "target" => it.target = Some(Target { value: text, variant_type: a.attr("type").map(str::to_string) }),
            "accel" => {
                it.accel = Some(text);
                it.accel_from = Some(super::model::AccelFrom::MenuAttribute);
            }
            "custom" => it.custom = Some(text),
            "hidden-when" => it.hidden_when = Some(text),
            _ => it.attributes.push((name.to_string(), text)),
        }
    }
    // An item with a link is a section or submenu in GMenu terms.
    let link = el.elements().find(|c| c.name == "link" && matches!(c.attr("name"), Some("section" | "submenu")));
    match link {
        Some(link) => {
            let mut g = MenuGroup { label: it.label.take(), entries: entries(link, depth + 1, cut), ..Default::default() };
            g.attributes = it.attributes;
            if let Some(a) = it.action {
                g.attributes.push(("action".into(), a));
            }
            if link.attr("name") == Some("section") {
                MenuEntry::Section(g)
            } else {
                MenuEntry::Submenu(g)
            }
        }
        None => MenuEntry::Item(it),
    }
}
