//! `GtkShortcut` bindings (r7 S3): a `GtkShortcutController`'s shortcuts
//! whose `action` is `action(scope.name)`. Unlike a shortcuts dialog or a
//! menu `accel` attribute, these are the bindings themselves; but only a
//! controller in the main window's tree binds a key of the window's
//! commands. A dialog's, another window's or a popover's controller binds
//! its own (`Escape` or Ctrl+W to `window.close` in a print dialog or a
//! properties window would put Escape on the main window's Close).
//!
//! Eligible, from the `.ui` files alone:
//! - the controller's nearest container is an `<object>` of an
//!   application window class (`AdwApplicationWindow`,
//!   `GtkApplicationWindow`), or a `<template>` that is a main window
//!   (its parent is an application window class), or a template whose
//!   class some eligible template holds as an `<object>` (Papers'
//!   `PpsDocumentView` inside its window), followed through at most
//!   [`super::attach::MAX_TEMPLATE_NESTING`] templates;
//! - a container is the nearest enclosing `<template>`, or a nearer
//!   `<object>` whose class is a window, dialog or popover (its name ends
//!   in `Window` or `Dialog`, or holds `Popover`): anything inside one of
//!   those is that one's, never the main window's;
//! - a template whose parent class is a window, dialog or popover other
//!   than an application window is never eligible, wherever it is held.
//!
//! Everything else (a controller in a template nothing places, or in an
//! object built in code) is left out. Shortcuts whose `action` is
//! `activate`, `signal(...)`, `callback(...)` or missing are not actions.

use std::collections::HashSet;

use super::attach::MAX_TEMPLATE_NESTING;
use super::model::{BindingDraft, Provenance};
use super::xml::Element;

/// The classes of a main window.
pub const APP_WINDOWS: &[&str] = &["AdwApplicationWindow", "GtkApplicationWindow"];

/// Whether `class` is a window, a dialog or a popover of any kind.
pub fn is_window_like(class: &str) -> bool {
    class.ends_with("Window") || class.ends_with("Dialog") || class.contains("Popover")
}

/// Where an element sits: its nearest container.
#[derive(Debug, Clone, PartialEq)]
enum Container {
    /// Directly in a document's top level, no template or window around.
    None,
    /// An `<object>` of a window, dialog or popover class.
    Object(String),
    /// A `<template>`'s class.
    Template(String),
}

/// What one document says: its templates, where it holds each class, and
/// its shortcuts with their containers.
#[derive(Debug, Default)]
pub struct DocBindings {
    /// (template class, parent class).
    templates: Vec<(String, String)>,
    /// (class held as an `<object>`, its container).
    held: Vec<(String, Container)>,
    shortcuts: Vec<(BindingDraft, Container)>,
}

/// Reads one parsed document.
pub fn scan(root: &Element, provenance: &Provenance) -> DocBindings {
    let mut out = DocBindings::default();
    walk(root, &Container::None, provenance, &mut out);
    out
}

fn walk(el: &Element, container: &Container, provenance: &Provenance, out: &mut DocBindings) {
    let mut inner = container.clone();
    match el.name.as_str() {
        "template" => {
            let class = el.attr("class").unwrap_or_default().to_string();
            out.templates.push((
                class.clone(),
                el.attr("parent").unwrap_or_default().to_string(),
            ));
            inner = Container::Template(class);
        }
        "object" => {
            let class = el.attr("class").unwrap_or_default();
            out.held.push((class.to_string(), container.clone()));
            if class == "GtkShortcutController" {
                shortcuts(el, container, provenance, out);
            }
            if is_window_like(class) {
                inner = Container::Object(class.to_string());
            }
        }
        _ => {}
    }
    for kid in el.elements() {
        walk(kid, &inner, provenance, out);
    }
}

/// The controller's `<child><object class="GtkShortcut">` entries.
fn shortcuts(
    controller: &Element,
    container: &Container,
    provenance: &Provenance,
    out: &mut DocBindings,
) {
    let children = controller
        .elements()
        .filter(|c| c.name == "child")
        .flat_map(|c| c.elements());
    for sc in children.filter(|o| o.name == "object" && o.attr("class") == Some("GtkShortcut")) {
        let prop = |name: &str| {
            sc.elements()
                .find(|p| p.name == "property" && p.attr("name") == Some(name))
                .map(|p| p.text().trim().to_string())
                .filter(|t| !t.is_empty())
        };
        let (Some(trigger), Some(action)) = (
            prop("trigger"),
            prop("action").as_deref().and_then(action_of),
        ) else {
            continue;
        };
        let binding = BindingDraft {
            trigger,
            action,
            target: prop("arguments").map(|a| plain(&a)),
            eligible: false,
            provenance: provenance.clone(),
        };
        out.shortcuts.push((binding, container.clone()));
    }
}

/// `action(win.foo)` → `win.foo`, for a valid scoped action name.
fn action_of(text: &str) -> Option<String> {
    let name = text.strip_prefix("action(")?.strip_suffix(')')?.trim();
    (crate::actions::action_name_is_valid(name) && name.contains('.')).then(|| name.to_string())
}

/// GVariant text as plain text: a quoted string unquoted, else as is.
fn plain(text: &str) -> String {
    let quoted = |q: char| {
        text.strip_prefix(q)
            .and_then(|t| t.strip_suffix(q))
            .filter(|t| !t.contains([q, '\\']))
    };
    quoted('\'')
        .or_else(|| quoted('"'))
        .unwrap_or(text)
        .to_string()
}

/// Every document's shortcuts, each marked eligible or not.
pub fn resolve(docs: Vec<DocBindings>) -> Vec<BindingDraft> {
    let templates: Vec<&(String, String)> = docs.iter().flat_map(|d| &d.templates).collect();
    let dialog_template = |class: &str| {
        templates.iter().any(|(c, parent)| {
            c == class && is_window_like(parent) && !APP_WINDOWS.contains(&parent.as_str())
        })
    };
    let mut main: HashSet<&str> = templates
        .iter()
        .filter(|(c, parent)| APP_WINDOWS.contains(&parent.as_str()) && !c.is_empty())
        .map(|(c, _)| c.as_str())
        .collect();
    let held = || docs.iter().flat_map(|d| &d.held);
    for _ in 0..MAX_TEMPLATE_NESTING {
        let next: Vec<&str> = held()
            .filter(|(class, at)| {
                !main.contains(class.as_str())
                    && !dialog_template(class)
                    && matches!(at, Container::Template(t) if main.contains(t.as_str()))
            })
            .map(|(class, _)| class.as_str())
            .collect();
        if next.is_empty() {
            break;
        }
        main.extend(next);
    }
    let mut out = vec![];
    for (mut binding, container) in docs.iter().flat_map(|d| d.shortcuts.iter().cloned()) {
        binding.eligible = match &container {
            Container::Object(class) => APP_WINDOWS.contains(&class.as_str()),
            Container::Template(class) => main.contains(class.as_str()),
            Container::None => false,
        };
        out.push(binding);
    }
    out
}
