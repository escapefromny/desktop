//! The name table: an allowlist of exact scoped action names.

use super::{exported, ov, plain, stateful, table};
use crate::actions::standard::{allowed_names, standard_menus, with_defaults};
use crate::actions::ActionTable;
use crate::defaults::build_default_menus;
use crate::menu::wire::{from_wire, Origin};
use crate::menu::{Item, Kind, Source};

/// (menu label, item label, action, fallback keystroke) for every
/// standard item. None of them shows an accelerator of its own: the name
/// table knows the action, not the app's key (R2-1).
fn flat(menus: &[Item]) -> Vec<(String, String, String, String)> {
    menus
        .iter()
        .flat_map(|m| {
            m.children.iter().map(|i| {
                assert_eq!(i.accel, "", "{}: a name-table item shows no accelerator", i.label);
                let keys = i.keystroke().unwrap_or_default().to_string();
                (m.label.clone(), i.label.clone(), i.action_name().unwrap_or_default().to_string(), keys)
            })
        })
        .collect()
}

fn actions(menus: &[Item]) -> Vec<String> {
    flat(menus).into_iter().map(|(_, _, a, _)| a).collect()
}

#[test]
fn every_standard_command_from_its_usual_name() {
    let t = exported(&[
        "app.about", "app.preferences", "app.quit", "app.new-window", "win.new-tab", "win.close",
        "win.undo", "win.redo", "win.fullscreen", "app.shortcuts", "app.help",
    ]);
    let rows = flat(&standard_menus(&t));
    let want = [
        ("", "About", "app.about", ""),
        ("", "Preferences", "app.preferences", "<Primary>comma"),
        ("", "Quit", "app.quit", "<Primary>q"),
        ("File", "New Window", "app.new-window", "<Primary>n"),
        ("File", "New Tab", "win.new-tab", "<Primary>t"),
        ("File", "Close Window", "win.close", "<Primary>w"),
        ("Edit", "Undo", "win.undo", "<Primary>z"),
        ("Edit", "Redo", "win.redo", "<Primary><Shift>z"),
        ("View", "Fullscreen", "win.fullscreen", "F11"),
        // Run by its action only, no keystroke fallback (R2-2).
        ("Help", "Keyboard Shortcuts", "app.shortcuts", ""),
        ("Help", "Help", "app.help", "F1"),
    ];
    let want: Vec<_> = want.iter().map(|(m, l, a, k)| (m.to_string(), l.to_string(), a.to_string(), k.to_string())).collect();
    assert_eq!(rows, want);
}

#[test]
fn items_run_the_exported_action_then_the_keystroke() {
    let menus = standard_menus(&exported(&["app.about", "app.quit"]));
    let app = &menus[0];
    assert_eq!(app.kind, Kind::Submenu);
    assert_eq!(app.children[0].sources, vec![Source::GtkAction { name: "app.about".into(), target: None }]);
    assert_eq!(app.children[1].sources, vec![
        Source::GtkAction { name: "app.quit".into(), target: None },
        Source::Keys { accel: "<Primary>q".into() },
    ]);
    assert!(menus.iter().all(|m| m.provenance == "name-table"));
    assert!(app.children.iter().all(|i| i.provenance == "name-table"));
}

#[test]
fn aliases_are_recognized() {
    for (name, label) in [
        ("app.settings", "Preferences"),
        ("win.show-preferences", "Preferences"),
        ("win.preferences", "Preferences"),
        ("app.show-preferences", "Preferences"),
        ("app.prefs", "Preferences"),
        ("win.about", "About"),
        ("app.show-about", "About"),
        ("win.show-help-overlay", "Keyboard Shortcuts"),
        ("app.show-help-overlay", "Keyboard Shortcuts"),
        ("win.shortcuts", "Keyboard Shortcuts"),
        ("app.show-shortcuts", "Keyboard Shortcuts"),
        ("win.help", "Help"),
        ("app.show-help", "Help"),
        ("win.show-help", "Help"),
        ("win.new-window", "New Window"),
        ("app.new-tab", "New Tab"),
        ("win.close-window", "Close Window"),
        ("app.undo", "Undo"),
        ("app.redo", "Redo"),
        ("win.toggle-fullscreen", "Fullscreen"),
    ] {
        let rows = flat(&standard_menus(&exported(&[name])));
        assert_eq!(rows.len(), 1, "{name}: {rows:?}");
        assert_eq!((rows[0].1.as_str(), rows[0].2.as_str()), (label, name));
    }
}

#[test]
fn one_item_per_command_the_first_alias_exported_wins() {
    let t = exported(&["win.show-preferences", "app.settings", "app.preferences", "win.show-help-overlay", "app.shortcuts"]);
    assert_eq!(actions(&standard_menus(&t)), ["app.preferences", "app.shortcuts"]);
    let t = exported(&["win.show-preferences", "app.settings"]);
    assert_eq!(actions(&standard_menus(&t)), ["app.settings"]);
}

#[test]
fn unknown_and_destructive_names_never_become_items() {
    // What F1 apps export besides their menus, and lookalikes of the
    // table's names in the wrong scope or spelling.
    let t = exported(&[
        "app.kill", "win.kill-app-process", "app.power-off", "win.power-off", "win.format-disk",
        "win.treeview-trash", "view.delete-permanently-shortcut", "win.delete", "app.reset",
        "win.quit", "app.close", "unity.quit", "app.Quit", "app.quit-all", "win.about-disk",
        "page.undo", "text.undo", "app.new", "win.save", "win.copy", "app.fullscreen",
    ]);
    assert!(standard_menus(&t).is_empty(), "{:?}", flat(&standard_menus(&t)));
    // Mixed in with allowed names, they still stay out.
    let mut mixed = exported(&["app.kill", "app.power-off", "win.format-disk", "app.quit"]);
    mixed.0.insert("app.about".into(), plain(false));
    assert_eq!(actions(&standard_menus(&mixed)), ["app.about", "app.quit"]);
    for name in allowed_names() {
        for bad in ["kill", "power-off", "format", "delete", "trash", "reset", "remove"] {
            assert!(!name.contains(bad), "{name}");
        }
    }
}

#[test]
fn disabled_and_stateful_actions_are_items_but_parameterized_ones_are_not() {
    let t = table(&[
        ("win.undo", plain(false)),
        ("win.fullscreen", stateful("", ov(false))),
        ("app.new-window", stateful("s", ov(""))),
        ("app.help", super::ActionDesc { enabled: true, param: "s".into(), state: None }),
    ]);
    assert_eq!(actions(&standard_menus(&t)), ["win.undo", "win.fullscreen"]);
    // A parameterized alias does not hide a usable one.
    let t = table(&[("app.new-window", stateful("s", ov(""))), ("win.new-window", plain(true))]);
    assert_eq!(actions(&standard_menus(&t)), ["win.new-window"]);
}

#[test]
fn nothing_exported_gives_no_standard_menus() {
    assert!(standard_menus(&ActionTable::default()).is_empty());
}

fn defaults() -> Vec<Item> {
    build_default_menus().iter().map(|m| from_wire(m, Origin::Curated)).collect()
}

#[test]
fn step_five_puts_the_standard_menus_before_the_defaults() {
    let standard = standard_menus(&exported(&["app.quit", "app.new-window"]));
    let menus = with_defaults(standard.clone(), defaults());
    assert_eq!(menus.len(), standard.len() + 3);
    assert_eq!(menus[..standard.len()], standard[..]);
    let labels: Vec<_> = menus[standard.len()..].iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels, ["File", "Edit", "View"]);
    // The default New (Ctrl+N) gives way to New Window (Ctrl+N); the rest
    // of the defaults stay.
    let file: Vec<_> = menus[standard.len()].children.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(file, ["Open", "", "Save", "Save As", "", "Close"]);
}

#[test]
fn step_five_without_standard_items_is_the_defaults() {
    assert_eq!(with_defaults(vec![], defaults()), defaults());
}
