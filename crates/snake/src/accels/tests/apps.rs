//! App-shaped drafts (fixtures modelled on the r7 excerpts), through the
//! harvest and the rules: which keys each source gives, and the traps.

use super::*;
use crate::accels::annotate::annotate;
use crate::accels::AccelFrom::{self, *};
use crate::harvest::model::{MenuEntry, MenuItemDraft};

const ADW: &[&str] = &["libadwaita-1.so.0", "libgtk-4.so.1"];

fn text_editor() -> AppDraft {
    draft_of(
        &[
            (
                "/org/gnome/TextEditor/ui/editor-window.ui",
                fixture("texteditor/editor-window.ui"),
            ),
            (
                "/org/gnome/TextEditor/shortcuts-dialog.ui",
                fixture("texteditor/shortcuts-dialog.ui"),
            ),
        ],
        ADW,
    )
}

fn papers() -> AppDraft {
    draft_of(
        &[
            (
                "/org/gnome/papers/ui/window.ui",
                fixture("papers/window.ui"),
            ),
            (
                "/org/gnome/papers/ui/document-view.ui",
                fixture("papers/document-view.ui"),
            ),
            (
                "/org/gnome/papers/shortcuts-dialog.ui",
                fixture("papers/shortcuts-dialog.ui"),
            ),
        ],
        ADW,
    )
}

/// Every annotated item, by (menu id, label).
fn items(draft: &AppDraft, app_id: &str) -> Vec<(String, MenuItemDraft)> {
    let k = AppKeys::new(Inputs::from_draft(draft, Some(app_id), None));
    let mut out = vec![];
    fn collect(id: &str, es: &[MenuEntry], out: &mut Vec<(String, MenuItemDraft)>) {
        for e in es {
            match e {
                MenuEntry::Item(i) => out.push((id.to_string(), i.clone())),
                MenuEntry::Section(g) | MenuEntry::Submenu(g) => collect(id, &g.entries, out),
            }
        }
    }
    for m in &draft.menus {
        let mut entries = m.entries.clone();
        annotate(&mut entries, &k);
        collect(&m.id, &entries, &mut out);
    }
    out
}

fn of(items: &[(String, MenuItemDraft)], label: &str) -> (Option<String>, Option<AccelFrom>) {
    let it = &items
        .iter()
        .find(|(_, i)| i.label.as_ref().is_some_and(|l| l.text == label))
        .unwrap_or_else(|| panic!("{label}"))
        .1;
    (it.accel.clone(), it.accel_from)
}

fn k(accel: &str, from: AccelFrom) -> (Option<String>, Option<AccelFrom>) {
    (Some(accel.into()), Some(from))
}

#[test]
fn text_editor_keys_come_from_its_attributes_bindings_dialog_and_toolkit() {
    let d = text_editor();
    let items = items(&d, "org.gnome.TextEditor");
    assert_eq!(of(&items, "_New Window"), k("<Primary>n", MenuAttribute));
    assert_eq!(
        of(&items, "P_references"),
        k("<Primary>comma", MenuAttribute)
    );
    // Its own F11, although F11 is also bound to win.toggle-fullscreen.
    assert_eq!(of(&items, "_Fullscreen"), k("F11", MenuAttribute));
    // "Show keyboard shortcuts" is a title the layout table gives the
    // command; the toolkit rule would agree.
    assert_eq!(
        of(&items, "_Keyboard Shortcuts"),
        k("<Primary>question", ShortcutTitle)
    );
    // <Primary>f is listed under two dialog titles: only the attribute.
    assert_eq!(of(&items, "_Find/Replace…"), k("<Primary>f", MenuAttribute));
    // The tab menu's Close: its attribute and "Close document" agree.
    assert_eq!(of(&items, "_Close"), k("<Primary>w", MenuAttribute));
    assert_eq!(of(&items, "_Discard Changes"), (None, None));
    assert_eq!(of(&items, "_About Text Editor"), (None, None));
}

#[test]
fn text_editor_binds_from_its_window_template() {
    let d = text_editor();
    let bound: Vec<(&str, &str, bool)> = d
        .bindings
        .iter()
        .map(|b| (b.trigger.as_str(), b.action.as_str(), b.eligible))
        .collect();
    // F9 → `activate` on the menu button is a widget's, not an action.
    assert_eq!(
        bound,
        [
            ("F11", "win.toggle-fullscreen", true),
            ("<Alt>w", "settings.wrap-text", true)
        ]
    );
    let keys = AppKeys::new(Inputs::from_draft(&d, Some("org.gnome.TextEditor"), None));
    assert_eq!(
        keys.key(&at("settings.wrap-text"), &[], None)
            .map(|k| (k.accel, k.from)),
        Some(("<Alt>w".into(), GtkShortcut))
    );
}

#[test]
fn papers_document_view_bindings_are_the_main_windows() {
    let d = papers();
    assert!(d.bindings.iter().all(|b| b.eligible), "{:?}", d.bindings);
    let items = items(&d, "org.gnome.Papers");
    assert_eq!(of(&items, "_Print…"), k("<Primary>p", GtkShortcut));
    assert_eq!(
        of(&items, "Sign _Digitally…"),
        k("<Primary><Alt>s", ShortcutAction)
    );
    // `w` → doc.sizing-mode('fit-width') is the binding, but an
    // unmodified letter is never shown on an item.
    let fit = d
        .bindings
        .iter()
        .find(|b| b.action == "doc.sizing-mode")
        .unwrap();
    assert_eq!(fit.target.as_deref(), Some("fit-width"));
    assert_eq!(of(&items, "Fit _Width"), (None, None));
    let keys = AppKeys::new(Inputs::from_draft(&d, Some("org.gnome.Papers"), None));
    for (action, want) in [
        ("doc.find", "<Primary>f"),
        ("doc.undo", "<Primary>z"),
        ("doc.redo", "<Primary><Shift>z"),
    ] {
        assert_eq!(
            keys.key(&at(action), &[], None).unwrap().accel,
            want,
            "{action}"
        );
    }
    // win.close is named with no key: runtime only.
    assert_eq!(keys.key(&at("win.close"), &["Close Window"], None), None);
    assert_eq!(keys.runtime_title("win.close"), Some("Close Window"));
}

#[test]
fn a_dialogs_or_another_windows_controller_binds_nothing_of_the_main_window() {
    let d = draft_of(
        &[
            ("/org/gnome/Loupe/print.ui", fixture("loupe/print.ui")),
            (
                "/org/gnome/Loupe/shortcuts-dialog.ui",
                fixture("loupe/shortcuts-dialog.ui"),
            ),
            (
                "/org/gnome/nautilus/ui/nautilus-properties-window.ui",
                fixture("nautilus/properties-window.ui"),
            ),
        ],
        ADW,
    );
    assert_eq!(d.bindings.len(), 2);
    assert!(
        d.bindings
            .iter()
            .all(|b| !b.eligible && b.action == "window.close"),
        "{:?}",
        d.bindings
    );
    let keys = AppKeys::new(Inputs::from_draft(&d, Some("org.gnome.Loupe"), None));
    // Neither Escape nor the print dialog's Ctrl+W reaches Close Window.
    assert_eq!(keys.key(&at("window.close"), &["Close Window"], None), None);
    assert_eq!(keys.runtime_title("window.close"), Some("Close Window"));
}

#[test]
fn the_toolkit_rule_needs_libadwaita_and_the_dialog_at_the_apps_own_path() {
    let docs = |resource: &str, text: String| vec![(resource.to_string(), text)];
    let dialog = fixture("nautilus/shortcuts-dialog.ui");
    let rule = |docs: Vec<(String, String)>, needed: &[&str], app_id: Option<&str>| {
        let docs: Vec<(&str, String)> = docs.iter().map(|(r, t)| (r.as_str(), t.clone())).collect();
        Inputs::from_draft(&draft_of(&docs, needed), app_id, None).toolkit_shortcuts
    };
    let at_path = docs("/org/gnome/nautilus/shortcuts-dialog.ui", dialog.clone());
    // The path is compared case-insensitively (Nautilus: /org/gnome/nautilus).
    assert!(rule(at_path.clone(), ADW, Some("org.gnome.Nautilus")));
    assert!(!rule(
        at_path.clone(),
        &["libgtk-4.so.1"],
        Some("org.gnome.Nautilus")
    ));
    assert!(!rule(at_path.clone(), ADW, Some("org.gnome.Other")));
    assert!(!rule(at_path, ADW, None));
    assert!(!rule(
        docs("/org/gnome/nautilus/ui/shortcuts-dialog.ui", dialog.clone()),
        ADW,
        Some("org.gnome.Nautilus")
    ));
    assert!(!rule(
        docs("/org/gnome/nautilus/shortcuts.ui", dialog.clone()),
        ADW,
        Some("org.gnome.Nautilus")
    ));
    // Rooted at something else (the old GtkShortcutsWindow).
    let window = fixture("shortcuts-gtk.ui");
    assert!(!rule(
        docs("/org/gnome/nautilus/shortcuts-dialog.ui", window),
        ADW,
        Some("org.gnome.Nautilus")
    ));
    // A template whose parent is AdwShortcutsDialog counts.
    let template =
        "<interface><template class=\"MyShortcuts\" parent=\"AdwShortcutsDialog\"/></interface>"
            .to_string();
    assert!(rule(
        docs("/org/example/App/shortcuts-dialog.ui", template),
        ADW,
        Some("org.example.App")
    ));
}
