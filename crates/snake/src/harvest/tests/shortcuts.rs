//! Shortcuts-dialog items the dialog never shows as a key of their own
//! are left out (r7 section 6).

use crate::harvest::model::{Provenance, ResourceOrigin};
use crate::harvest::shortcuts::shortcuts;
use crate::harvest::xml::parse;

fn titles(items: &str) -> Vec<(String, Option<String>)> {
    let prov = Provenance {
        file: "/bin/x".into(),
        origin: ResourceOrigin::Inline { offset: 0 },
    };
    let doc =
        format!("<interface><object class=\"AdwShortcutsDialog\">{items}</object></interface>");
    shortcuts(&parse(&doc).unwrap(), &prov)
        .into_iter()
        .map(|s| (s.title.text, s.accelerator))
        .collect()
}

fn item(class: &str, title: &str, extra: &str) -> String {
    format!("<child><object class=\"{class}\"><property name=\"title\">{title}</property><property name=\"accelerator\">&lt;alt&gt;Left</property>{extra}</object></child>")
}

#[test]
fn right_to_left_items_are_dropped() {
    let dir = |v: &str| format!("<property name=\"direction\">{v}</property>");
    let mut items = String::new();
    for (title, value) in [
        ("a", "0"),
        ("b", "1"),
        ("c", "2"),
        ("d", "ltr"),
        ("e", "rtl"),
        ("f", "GTK_TEXT_DIR_RTL"),
        ("g", "GTK_TEXT_DIR_LTR"),
        ("h", "none"),
    ] {
        items += &item("AdwShortcutsItem", title, &dir(value));
    }
    items += &item("AdwShortcutsItem", "i", "");
    let kept: Vec<String> = titles(&items).into_iter().map(|(t, _)| t).collect();
    assert_eq!(kept, ["a", "b", "d", "g", "h", "i"]);
}

#[test]
fn only_accelerator_shortcut_types_are_kept() {
    let ty = |v: &str| format!("<property name=\"shortcut-type\">{v}</property>");
    let mut items = String::new();
    for (title, value) in [
        ("accel", "accelerator"),
        ("zero", "0"),
        ("enum", "GTK_SHORTCUT_ACCELERATOR"),
        ("pinch", "gesture-pinch"),
        ("swipe", "gesture-two-finger-swipe-left"),
        ("gesture", "gesture"),
        ("one", "1"),
    ] {
        items += &item("GtkShortcutsShortcut", title, &ty(value));
    }
    items += &item("GtkShortcutsShortcut", "unset", "");
    let kept: Vec<String> = titles(&items).into_iter().map(|(t, _)| t).collect();
    assert_eq!(kept, ["accel", "zero", "enum", "unset"]);
}

#[test]
fn nautilus_go_back_keeps_its_left_to_right_key_only() {
    let doc = std::fs::read_to_string(format!(
        "{}/tests/fixtures/harvest/nautilus/shortcuts-dialog.ui",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let prov = Provenance {
        file: "/bin/x".into(),
        origin: ResourceOrigin::Inline { offset: 0 },
    };
    let back: Vec<_> = shortcuts(&parse(&doc).unwrap(), &prov)
        .into_iter()
        .filter(|s| s.title.text == "Go Back")
        .collect();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].accelerator.as_deref(), Some("<alt>Left"));
}
