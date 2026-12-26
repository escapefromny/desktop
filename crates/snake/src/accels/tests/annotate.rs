//! A draft's items annotated with their keys (`annotate`), on the
//! harvester's own fixtures.

use super::*;
use crate::accels::annotate::{annotate, summary};
use crate::harvest::model::*;

/// Every item of the fixture menus, by action, after annotating, and the
/// notes it gave.
fn matched(menus: &str, dialog: &str) -> (Vec<(String, MenuItemDraft)>, Vec<String>) {
    let mut d = draft_of(
        &[("/m.ui", fixture(menus)), ("/s.ui", fixture(dialog))],
        &[],
    );
    let k = AppKeys::new(Inputs::from_draft(&d, None, None));
    let mut out = Vec::new();
    let mut notes = Vec::new();
    fn collect(es: &[MenuEntry], out: &mut Vec<(String, MenuItemDraft)>) {
        for e in es {
            match e {
                MenuEntry::Item(i) => out.push((i.action.clone().unwrap_or_default(), i.clone())),
                MenuEntry::Section(g) | MenuEntry::Submenu(g) => collect(&g.entries, out),
            }
        }
    }
    for m in &mut d.menus {
        notes.extend(annotate(&mut m.entries, &k));
        collect(&m.entries, &mut out);
    }
    (out, notes)
}

fn get(items: &[(String, MenuItemDraft)], action: &str) -> MenuItemDraft {
    items
        .iter()
        .find(|(a, _)| a == action)
        .unwrap_or_else(|| panic!("{action}"))
        .1
        .clone()
}

fn accel(it: &MenuItemDraft) -> (Option<&str>, Option<AccelFrom>) {
    (it.accel.as_deref(), it.accel_from)
}

#[test]
fn normalization() {
    use crate::accels::normalize_title;
    assert_eq!(normalize_title("_Open…"), "open");
    assert_eq!(normalize_title("Save _As..."), "save as");
    assert_eq!(normalize_title("  Save   As  "), "save as");
    assert_eq!(normalize_title("SAVE AS"), "save as");
    assert_eq!(normalize_title("Find/_Replace…"), "find/replace");
    assert_eq!(normalize_title("Snake__Case"), "snake_case");
    assert_eq!(normalize_title("…"), "");
    assert_eq!(normalize_title(""), "");
}

#[test]
fn accelerators_by_title_and_action() {
    let (items, notes) = matched("menus.ui", "shortcuts-adw.ui");
    // The menu's own accel and the dialog's "New Window" (<ctrl><alt>n)
    // disagree: neither is shown (before B1-7 the attribute won).
    let nw = get(&items, "app.new-window");
    assert_eq!(accel(&nw), (None, None));
    assert!(
        notes
            .iter()
            .any(|n| n.contains("app.new-window: sources disagree")),
        "{notes:?}"
    );
    // Mnemonic and ellipsis stripped: "_Open…" = "Open"; keys canonical.
    assert_eq!(
        accel(&get(&items, "win.open")),
        (Some("<Primary>o"), Some(AccelFrom::ShortcutTitle))
    );
    // "Save _As..." = "Save As".
    assert_eq!(
        accel(&get(&items, "win.save-as")),
        (Some("<Primary><Shift>s"), Some(AccelFrom::ShortcutTitle))
    );
    // Case-insensitive, and the first of several accelerators.
    assert_eq!(get(&items, "win.fullscreen").accel.as_deref(), Some("F11"));
    // An action-name item has no key in the file: none, the title kept.
    let sc = get(&items, "app.shortcuts");
    assert_eq!(accel(&sc), (None, None));
    assert_eq!(sc.shortcut_title.as_deref(), Some("Show Shortcuts"));
    // Two "Close" items that disagree: none.
    let close = get(&items, "win.close");
    assert_eq!((close.accel, close.shortcut_title), (None, None));
    // Two "Copy" items that agree.
    assert_eq!(get(&items, "win.copy").accel.as_deref(), Some("<Primary>c"));
    // No source at all.
    let about = get(&items, "app.about");
    assert_eq!(
        (about.accel, about.accel_from, about.shortcut_title),
        (None, None, None)
    );
}

#[test]
fn an_action_name_item_with_an_accelerator_gives_it() {
    let doc = r#"<interface><menu id="m"><item><attribute name="label">Totally Different</attribute>
        <attribute name="action">win.both</attribute></item>
        <item><attribute name="label">Print</attribute><attribute name="action">win.other-print</attribute></item>
        <item><attribute name="custom">w</attribute></item></menu></interface>"#;
    let mut d = draft_of(
        &[
            ("/m.ui", doc.into()),
            ("/s.ui", fixture("shortcuts-gtk.ui")),
        ],
        &[],
    );
    let k = AppKeys::new(Inputs::from_draft(&d, None, None));
    annotate(&mut d.menus[0].entries, &k);
    let MenuEntry::Item(both) = &d.menus[0].entries[0] else {
        panic!()
    };
    assert_eq!(
        accel(both),
        (Some("<Primary>b"), Some(AccelFrom::ShortcutAction))
    );
    // "Print" in the dialog names win.print without a key: a title match
    // needs an accelerator, so nothing is set.
    let MenuEntry::Item(print) = &d.menus[0].entries[1] else {
        panic!()
    };
    assert_eq!(
        (print.accel.clone(), print.shortcut_title.clone()),
        (None, None)
    );
    let MenuEntry::Item(custom) = &d.menus[0].entries[2] else {
        panic!()
    };
    assert_eq!(custom.accel, None);
}

#[test]
fn annotating_never_adds_or_removes_items() {
    let before = draft_of(
        &[
            ("/m.ui", fixture("menus.ui")),
            ("/s.ui", fixture("shortcuts-adw.ui")),
        ],
        &[],
    );
    let mut after = before.clone();
    let k = AppKeys::new(Inputs::from_draft(&before, None, None));
    for m in &mut after.menus {
        annotate(&mut m.entries, &k);
    }
    fn shape(es: &[MenuEntry]) -> Vec<String> {
        es.iter()
            .flat_map(|e| match e {
                MenuEntry::Item(i) => vec![format!("{:?}{:?}{:?}", i.label, i.action, i.custom)],
                MenuEntry::Section(g) | MenuEntry::Submenu(g) => shape(&g.entries),
            })
            .collect()
    }
    for (b, a) in before.menus.iter().zip(&after.menus) {
        assert_eq!(shape(&b.entries), shape(&a.entries));
    }
    assert!(!format!("{:?}", after.menus).contains("win.present"));
}

#[test]
fn the_draft_keeps_only_the_items_own_attribute_until_it_is_used() {
    // The harvest itself matches nothing (the table is not part of it).
    let d = draft_of(
        &[
            ("/m.ui", fixture("menus.ui")),
            ("/s.ui", fixture("shortcuts-adw.ui")),
        ],
        &[],
    );
    let MenuEntry::Section(g) = &d.menus[0].entries[1] else {
        panic!("{:?}", d.menus[0].entries[1])
    };
    let MenuEntry::Item(open) = &g.entries[1] else {
        panic!()
    };
    assert_eq!(
        (open.action.as_deref(), open.accel.as_deref()),
        (Some("win.open"), None)
    );
}

#[test]
fn the_summary_names_the_table_the_runtime_keys_and_the_conflicts() {
    let k = keys(Inputs {
        table: vec![claim("app.preferences", "<Primary>comma")],
        dialog: vec![
            named("Quit", "app.quit", None),
            titled("Close\u{1b}", "<ctrl>w"),
            titled("Close\u{1b}", "<ctrl>q"),
        ],
        ..Default::default()
    });
    let s = summary(
        &k,
        "/t/org.example.App.json (build-id ab, probe on 2026-12-08)",
        &["\"X\" item note".into()],
    );
    assert!(s.starts_with("Accelerator table: /t/org.example.App.json (build-id ab, probe on 2026-12-08)\n  app.preferences = <Primary>comma\n"), "{s}");
    assert!(s.contains("Keys set at runtime (named in the shortcuts dialog with no accelerator): 1\n  app.quit \"Quit\"\n"), "{s}");
    assert!(
        s.contains("Accelerator conflicts (no key shown): 2\n"),
        "{s}"
    );
    assert!(s.contains("  \"X\" item note\n"), "{s}");
    // Text from the app's files is escaped.
    assert!(!s.chars().any(|c| c.is_control() && c != '\n'), "{s:?}");
}
