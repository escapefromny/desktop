//! Shortcuts dialogs: `AdwShortcutsDialog` (sections of `AdwShortcutsItem`)
//! and `GtkShortcutsWindow` (groups of `GtkShortcutsShortcut`). Each item
//! gives a title and an accelerator or an action name.
//!
//! Two kinds of item are left out, since the dialog never shows them as a
//! key of the item's own (r7 section 6): an item for right-to-left text
//! (`direction` RTL; Nautilus pairs "Go Back" Alt+Left for LTR with
//! Alt+Right for RTL), and a `GtkShortcutsShortcut` whose `shortcut-type`
//! is a gesture or another kind than an accelerator.

use super::builder::label_of;
use super::model::{Provenance, ShortcutDraft};
use super::xml::Element;

const GROUP_CLASSES: &[&str] = &["AdwShortcutsSection", "GtkShortcutsSection", "GtkShortcutsGroup"];
const ITEM_CLASSES: &[&str] = &["AdwShortcutsItem", "GtkShortcutsShortcut"];

/// A direct `<property name=...>` child of an object.
fn property<'a>(obj: &'a Element, name: &str) -> Option<&'a Element> {
    obj.elements().find(|c| c.name == "property" && c.attr("name") == Some(name))
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Every shortcut item in the document, in document order.
pub fn shortcuts(root: &Element, provenance: &Provenance) -> Vec<ShortcutDraft> {
    let mut out = Vec::new();
    visit(root, None, provenance, &mut out);
    out
}

fn visit(el: &Element, group: Option<&str>, provenance: &Provenance, out: &mut Vec<ShortcutDraft>) {
    let class = if el.name == "object" { el.attr("class") } else { None };
    let mut own_group: Option<String> = None;
    if let Some(class) = class {
        if GROUP_CLASSES.contains(&class) {
            own_group = property(el, "title").and_then(|p| non_empty(p.text()));
        }
        if ITEM_CLASSES.contains(&class) && !right_to_left(el) && is_accelerator(el) {
            let title = property(el, "title").map(label_of).unwrap_or_default();
            let accelerator = property(el, "accelerator").and_then(|p| non_empty(p.text()));
            let action_name = property(el, "action-name").and_then(|p| non_empty(p.text()));
            if !title.text.trim().is_empty() || accelerator.is_some() || action_name.is_some() {
                out.push(ShortcutDraft {
                    title,
                    group: group.map(str::to_string),
                    accelerator,
                    action_name,
                    provenance: provenance.clone(),
                });
            }
        }
    }
    let group = own_group.as_deref().or(group);
    for child in el.elements() {
        visit(child, group, provenance, out);
    }
}

/// GtkTextDirection's RTL, as GtkBuilder reads an enum: by number, nick
/// or name.
fn right_to_left(item: &Element) -> bool {
    let value = property(item, "direction").map(|p| p.text().trim().to_ascii_lowercase());
    matches!(value.as_deref(), Some("2" | "rtl" | "gtk_text_dir_rtl"))
}

/// GtkShortcutType's ACCELERATOR (also the default when not set).
fn is_accelerator(item: &Element) -> bool {
    let value = property(item, "shortcut-type").map(|p| p.text().trim().to_ascii_lowercase());
    matches!(value.as_deref(), None | Some("" | "0" | "accelerator" | "gtk_shortcut_accelerator"))
}

/// One `AdwShortcutsSection` of an `AdwShortcutsDialog`, as the dialog
/// shows it: its title (none for an untitled section) and its items in
/// order, right-to-left items left out (the dialog hides them in a
/// left-to-right locale).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogSection {
    pub title: Option<String>,
    pub items: Vec<DialogItem>,
}

/// One `AdwShortcutsItem`, its properties as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogItem {
    /// The msgid (`.ui` text, untranslated).
    pub title: String,
    pub accelerator: Option<String>,
    pub action_name: Option<String>,
    /// `action-target`, GVariant text.
    pub action_target: Option<String>,
}

/// The sections of the document's `AdwShortcutsDialog` (its first
/// top-level object or template), or None when it has none.
pub fn dialog_sections(root: &Element) -> Option<Vec<DialogSection>> {
    let top = root.elements().find(|e| matches!(e.name.as_str(), "object" | "template"))?;
    let class = if top.name == "object" { top.attr("class") } else { top.attr("parent") };
    if class != Some("AdwShortcutsDialog") {
        return None;
    }
    let is = |e: &Element, class: &str| e.name == "object" && e.attr("class") == Some(class);
    let text = |e: &Element, name: &str| property(e, name).and_then(|p| non_empty(p.text()));
    let sections = top
        .descendants()
        .into_iter()
        .filter(|e| is(e, "AdwShortcutsSection"))
        .map(|s| DialogSection {
            title: text(s, "title"),
            items: s
                .descendants()
                .into_iter()
                .filter(|e| is(e, "AdwShortcutsItem") && !right_to_left(e))
                .map(|i| DialogItem {
                    title: property(i, "title").map(|p| p.text()).unwrap_or_default(),
                    accelerator: text(i, "accelerator"),
                    action_name: text(i, "action-name"),
                    action_target: text(i, "action-target"),
                })
                .collect(),
        })
        .collect();
    Some(sections)
}
