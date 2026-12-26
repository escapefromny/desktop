//! Which `<menu>`s the app shows from its window's bars: a menu bar
//! (`GtkPopoverMenuBar`), or a menu button (`GtkMenuButton`,
//! `AdwSplitButton`, directly or through the `GtkPopoverMenu` set as its
//! popover) that sits in a header bar or action bar. These are the app's
//! own menus, opened by a click with nothing selected: Nautilus's main
//! menu and its view options (`view_menu`, in a template the header bar
//! holds), Text Editor's primary menu.
//!
//! Everything else is left unmarked: context menus (`AdwTabView`'s
//! `menu-model`, a `GtkPopoverMenu` built in code), menu buttons in list
//! rows, sidebars or search bars, and menus no `.ui` attaches at all. The
//! same rule G1 applies to GTK3 menu buttons (design.md, G1-11).
//!
//! GtkBuilder resolves a `menu-model` by id within one document, so a use
//! is matched to the menus of its own document. A menu button inside a
//! template (`<template class="NautilusViewControls">`) is in a bar when
//! some document places that template class inside one, followed through
//! at most [`MAX_TEMPLATE_NESTING`] templates.
//!
//! A menu button with `primary` set (`GtkMenuButton:primary`, the window's
//! main "hamburger" menu, which F10 opens) marks the menus it shows as the
//! app's primary menu, wherever the button sits (gtk4-inject-r2 F2: their
//! untitled sections merge into AppName).

use std::collections::HashSet;

use super::builder::parse_bool;
use super::model::{MenuDraft, Provenance};
use super::xml::Element;

/// Buttons whose menu opens on a click.
pub const BUTTONS: &[&str] = &["GtkMenuButton", "AdwSplitButton"];
/// Bars along a window's edge.
pub const BARS: &[&str] = &["AdwHeaderBar", "GtkHeaderBar", "GtkActionBar"];
/// An in-window menu bar.
pub const MENU_BAR: &str = "GtkPopoverMenuBar";
/// How many templates deep a bar is looked for.
pub const MAX_TEMPLATE_NESTING: usize = 8;

/// What one document says about where its menus are shown.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct DocRefs {
    /// Menu ids a menu bar, or a button inside a bar, of this document shows.
    pub direct: Vec<String>,
    /// (menu id, template class): a button shows the menu inside that
    /// template, and no bar of this document holds it.
    pub via_template: Vec<(String, String)>,
    /// Each `<object>`'s class, whether a bar holds it here, and the
    /// template it sits in.
    pub placements: Vec<Placement>,
    /// Menu ids a menu button with `primary` set shows, directly or
    /// through the `GtkPopoverMenu` set as its popover.
    pub primary: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub class: String,
    pub in_bar: bool,
    pub template: Option<String>,
}

/// Reads one parsed document.
pub fn scan(root: &Element) -> DocRefs {
    let mut out = DocRefs::default();
    walk(root, &mut vec![], None, &mut out);
    out
}

fn walk(el: &Element, stack: &mut Vec<String>, template: Option<&str>, out: &mut DocRefs) {
    let mut template = template;
    let pushed = match el.name.as_str() {
        "object" => el.attr("class").inspect(|class| {
            out.placements.push(Placement {
                class: class.to_string(),
                in_bar: stack.iter().any(|c| is_bar(c)),
                template: template.map(str::to_string),
            });
        }),
        "template" => {
            template = el.attr("class");
            // A template whose parent class is a bar is a bar itself.
            el.attr("parent").filter(|p| is_bar(p)).or(template)
        }
        _ => None,
    };
    if el.name == "object"
        && el.attr("class").is_some_and(|c| BUTTONS.contains(&c))
        && is_primary(el)
    {
        out.primary.extend(button_menus(el));
    }
    if let Some(class) = pushed {
        stack.push(class.to_string());
    }
    if el.name == "property" && matches!(el.attr("name"), Some("menu-model" | "menu_model")) {
        let id = el.text();
        let id = id.trim();
        if !id.is_empty() {
            menu_use(id, stack, template, out);
        }
    }
    for kid in el.elements() {
        walk(kid, stack, template, out);
    }
    if pushed.is_some() {
        stack.pop();
    }
}

/// A `menu-model` property naming `id`, on the object at the top of `stack`.
fn menu_use(id: &str, stack: &[String], template: Option<&str>, out: &mut DocRefs) {
    let n = stack.len();
    let Some(owner) = stack.last() else { return };
    let above = if owner == MENU_BAR {
        out.direct.push(id.to_string());
        return;
    } else if BUTTONS.contains(&owner.as_str()) {
        &stack[..n - 1]
    } else if owner == "GtkPopoverMenu" && n >= 2 && BUTTONS.contains(&stack[n - 2].as_str()) {
        &stack[..n - 2]
    } else {
        return;
    };
    if above.iter().any(|c| is_bar(c)) {
        out.direct.push(id.to_string());
    } else if let Some(t) = template {
        out.via_template.push((id.to_string(), t.to_string()));
    }
}

/// The button's own `<property name="primary">`, set true.
fn is_primary(button: &Element) -> bool {
    property(button, "primary").is_some_and(|p| parse_bool(&p.text()))
}

/// The menu ids a button shows: its own `menu-model`, and its popover's
/// when that is a `GtkPopoverMenu` given inline.
fn button_menus(button: &Element) -> Vec<String> {
    let model = |el: &Element| {
        let id = property(el, "menu-model")
            .or_else(|| property(el, "menu_model"))?
            .text();
        Some(id.trim().to_string()).filter(|id| !id.is_empty())
    };
    let popover = property(button, "popover")
        .and_then(|p| {
            p.elements()
                .find(|o| o.name == "object" && o.attr("class") == Some("GtkPopoverMenu"))
        })
        .and_then(model);
    model(button).into_iter().chain(popover).collect()
}

/// The element's direct `<property name=...>` child.
fn property<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    el.elements()
        .find(|p| p.name == "property" && p.attr("name") == Some(name))
}

fn is_bar(class: &str) -> bool {
    BARS.contains(&class)
}

/// Sets `shown_in_bar` on each menu a bar shows, and `primary` on each a
/// primary menu button shows, from every document's
/// references (`docs`, by the document's provenance).
pub fn mark(menus: &mut [MenuDraft], docs: &[(Provenance, DocRefs)]) {
    let placements = || docs.iter().flat_map(|(_, d)| &d.placements);
    // Classes a bar holds: directly, then one template level per round.
    let mut in_bar: HashSet<&str> = placements()
        .filter(|p| p.in_bar)
        .map(|p| p.class.as_str())
        .collect();
    for _ in 0..MAX_TEMPLATE_NESTING {
        let next: Vec<&str> = placements()
            .filter(|p| {
                !in_bar.contains(p.class.as_str())
                    && p.template.as_deref().is_some_and(|t| in_bar.contains(t))
            })
            .map(|p| p.class.as_str())
            .collect();
        if next.is_empty() {
            break;
        }
        in_bar.extend(next);
    }
    for menu in menus.iter_mut() {
        let shown = docs
            .iter()
            .filter(|(p, _)| *p == menu.provenance)
            .any(|(_, d)| {
                d.direct.contains(&menu.id)
                    || d.via_template
                        .iter()
                        .any(|(m, t)| *m == menu.id && in_bar.contains(t.as_str()))
            });
        menu.shown_in_bar = shown && !menu.id.is_empty();
        menu.primary = !menu.id.is_empty()
            && docs
                .iter()
                .any(|(p, d)| *p == menu.provenance && d.primary.contains(&menu.id));
    }
}
