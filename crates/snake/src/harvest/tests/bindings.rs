//! `GtkShortcut` bindings and which controllers are the main window's
//! (`harvest::bindings`).

use crate::harvest::bindings::{is_window_like, resolve, scan};
use crate::harvest::model::{BindingDraft, Provenance, ResourceOrigin};
use crate::harvest::xml::parse;

fn prov(resource: &str) -> Provenance {
    Provenance {
        file: "/bin/x".into(),
        origin: ResourceOrigin::ElfSection {
            section: ".gresource.x".into(),
            resource: resource.into(),
        },
    }
}

/// The bindings of documents given as bodies of `<interface>`.
fn bindings(docs: &[&str]) -> Vec<BindingDraft> {
    let scans = docs
        .iter()
        .enumerate()
        .map(|(i, body)| {
            scan(
                &parse(&format!("<interface>{body}</interface>")).unwrap(),
                &prov(&format!("/d{i}.ui")),
            )
        })
        .collect();
    resolve(scans)
}

/// A controller binding `trigger` to `action`.
fn controller(trigger: &str, action: &str) -> String {
    format!(
        "<child><object class=\"GtkShortcutController\"><child><object class=\"GtkShortcut\">\
         <property name=\"trigger\">{trigger}</property><property name=\"action\">{action}</property>\
         </object></child></object></child>"
    )
}

fn eligible(b: &[BindingDraft]) -> Vec<(&str, bool)> {
    b.iter().map(|b| (b.action.as_str(), b.eligible)).collect()
}

#[test]
fn a_main_window_templates_own_controller_is_eligible() {
    let doc = format!(
        "<template class=\"W\" parent=\"AdwApplicationWindow\">{}</template>",
        controller("F11", "action(win.fs)")
    );
    let b = bindings(&[&doc]);
    assert_eq!(eligible(&b), [("win.fs", true)]);
    assert_eq!(
        (b[0].trigger.as_str(), b[0].provenance.resource()),
        ("F11", Some("/d0.ui"))
    );
    let gtk = doc.replace("AdwApplicationWindow", "GtkApplicationWindow");
    assert_eq!(eligible(&bindings(&[&gtk])), [("win.fs", true)]);
    // An application window built as an object, not a template.
    let object = format!(
        "<object class=\"AdwApplicationWindow\">{}</object>",
        controller("F11", "action(win.fs)")
    );
    assert_eq!(eligible(&bindings(&[&object])), [("win.fs", true)]);
}

#[test]
fn templates_the_main_window_holds_are_eligible_across_documents() {
    let window =
        "<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwBin\">\
                  <child><object class=\"View\"/></child></object></child></template>";
    let view = format!("<template class=\"View\" parent=\"AdwBin\"><child><object class=\"Inner\"/></child>{}</template>", controller("&lt;Ctrl&gt;z", "action(doc.undo)"));
    let inner = format!(
        "<template class=\"Inner\" parent=\"GtkBox\">{}</template>",
        controller("&lt;Ctrl&gt;p", "action(doc.print)")
    );
    assert_eq!(
        eligible(&bindings(&[window, &view, &inner])),
        [("doc.undo", true), ("doc.print", true)]
    );
    // Not held by the main window: nothing.
    assert_eq!(
        eligible(&bindings(&[&view, &inner])),
        [("doc.undo", false), ("doc.print", false)]
    );
}

#[test]
fn template_nesting_is_followed_a_bounded_number_of_levels() {
    // W holds T0, T0 holds T1, ... each template binding one action.
    let mut docs = vec!["<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"T0\"/></child></template>".to_string()];
    for i in 0..10 {
        docs.push(format!(
            "<template class=\"T{i}\" parent=\"GtkBox\"><child><object class=\"T{}\"/></child>{}</template>",
            i + 1,
            controller("F1", &format!("action(win.a{i})"))
        ));
    }
    let docs: Vec<&str> = docs.iter().map(String::as_str).collect();
    let b = bindings(&docs);
    let n = crate::harvest::attach::MAX_TEMPLATE_NESTING;
    for (i, binding) in b.iter().enumerate() {
        assert_eq!(binding.eligible, i < n, "T{i}");
    }
}

#[test]
fn dialogs_windows_and_popovers_are_never_the_main_windows() {
    let c = controller("Escape|&lt;Ctrl&gt;w", "action(window.close)");
    for doc in [
        // A dialog's or another window's own template.
        format!("<template class=\"LpPrint\" parent=\"AdwDialog\">{c}</template>"),
        format!("<template class=\"Props\" parent=\"AdwWindow\">{c}</template>"),
        format!("<template class=\"Pop\" parent=\"GtkPopover\">{c}</template>"),
        // Inside a dialog, window or popover object within the main window.
        format!("<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"AdwAlertDialog\">{c}</object></child></template>"),
        format!("<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"GtkPopoverMenu\"><child><object class=\"GtkBox\">{c}</object></child></object></child></template>"),
        format!("<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"GtkWindow\">{c}</object></child></template>"),
        // A top-level object built in code, no window around it.
        format!("<object class=\"GtkBox\">{c}</object>"),
    ] {
        let b = bindings(&[&doc]);
        assert_eq!(eligible(&b), [("window.close", false)], "{doc}");
    }
    // A dialog template held by the main window is still the dialog's.
    let window = "<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"Props\"/></child></template>";
    let dialog = format!("<template class=\"Props\" parent=\"AdwWindow\">{c}</template>");
    assert_eq!(
        eligible(&bindings(&[window, &dialog])),
        [("window.close", false)]
    );
    // Neither is a template held inside a popover of the main window.
    let window = "<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"GtkPopover\"><child><object class=\"V\"/></child></object></child></template>";
    let held = format!("<template class=\"V\" parent=\"GtkBox\">{c}</template>");
    assert_eq!(
        eligible(&bindings(&[window, &held])),
        [("window.close", false)]
    );
}

#[test]
fn window_like_classes() {
    for class in [
        "AdwDialog",
        "AdwAlertDialog",
        "GtkWindow",
        "AdwApplicationWindow",
        "GtkPopover",
        "GtkPopoverMenu",
        "AdwPreferencesDialog",
    ] {
        assert!(is_window_like(class), "{class}");
    }
    for class in [
        "AdwBin",
        "GtkBox",
        "AdwOverlaySplitView",
        "AdwHeaderBar",
        "PpsDocumentView",
    ] {
        assert!(!is_window_like(class), "{class}");
    }
}

#[test]
fn only_action_shortcuts_with_a_trigger_are_bindings() {
    let shortcuts = [
        controller("F9", "activate"),
        controller("F2", "mnemonic-activate"),
        controller("F3", "signal(clicked)"),
        controller("F4", "callback(x)"),
        controller("F5", "nothing"),
        controller("F6", "action(bad name)"),
        controller("F7", "action(noscope)"),
        controller("", "action(win.empty-trigger)"),
        controller("F8", "action(win.ok)"),
        "<child><object class=\"GtkShortcutController\"><child><object class=\"GtkShortcut\"><property name=\"trigger\">F10</property></object></child></object></child>".into(),
    ];
    let doc = format!(
        "<template class=\"W\" parent=\"AdwApplicationWindow\">{}</template>",
        shortcuts.concat()
    );
    assert_eq!(eligible(&bindings(&[&doc])), [("win.ok", true)]);
}

#[test]
fn arguments_become_the_target_as_plain_text() {
    let arg = |a: &str| {
        let doc = format!(
            "<template class=\"W\" parent=\"AdwApplicationWindow\"><child><object class=\"GtkShortcutController\"><child>\
             <object class=\"GtkShortcut\"><property name=\"trigger\">&lt;Ctrl&gt;0</property>\
             <property name=\"action\">action(doc.zoom)</property><property name=\"arguments\">{a}</property></object>\
             </child></object></child></template>"
        );
        bindings(&[&doc])[0].target.clone()
    };
    assert_eq!(arg("'fit-width'").as_deref(), Some("fit-width"));
    assert_eq!(arg("\"page\"").as_deref(), Some("page"));
    assert_eq!(arg("1.").as_deref(), Some("1."));
    assert_eq!(arg("'it\\'s'").as_deref(), Some("'it\\'s'"));
}
