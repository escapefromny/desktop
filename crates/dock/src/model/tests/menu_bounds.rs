//! A host's menu of any size is cut to `MAX_ENTRIES` before it is shown.
use super::*;
use crate::log::sink::logged;
use crate::model::menu::{self, MAX_ENTRIES};

fn item(label: &str) -> MenuEntry {
    MenuEntry::Item {
        label: label.into(),
        command: serde_json::Map::new(),
        checked: false,
        sensitive: true,
    }
}

fn sub(label: &str, items: Vec<MenuEntry>) -> MenuEntry {
    MenuEntry::Submenu {
        label: label.into(),
        items,
    }
}

/// Entries in all, those inside submenus too.
fn count(e: &[MenuEntry]) -> usize {
    e.iter()
        .map(|e| match e {
            MenuEntry::Submenu { items, .. } => 1 + count(items),
            _ => 1,
        })
        .sum()
}

#[test]
fn a_menu_past_the_bound_keeps_its_first_entries_and_says_so_once() {
    let flat = |n: usize| -> Vec<MenuEntry> { (0..n).map(|i| item(&i.to_string())).collect() };
    let out = logged(|| assert_eq!(menu::kept(flat(MAX_ENTRIES)), flat(MAX_ENTRIES)));
    assert_eq!(out, "", "at the bound: all of it, nothing said");
    let out = logged(|| {
        assert_eq!(menu::kept(flat(MAX_ENTRIES + 1)), flat(MAX_ENTRIES));
        assert_eq!(menu::kept(flat(MAX_ENTRIES * 200)), flat(MAX_ENTRIES));
    });
    assert_eq!(
        out,
        format!(
            "efny-dock: a menu of {} entries: the dock shows the first {MAX_ENTRIES}\n",
            MAX_ENTRIES + 1
        )
    );
    // A submenu comes before what it holds, and counts as one.
    let nested = vec![item("first"), sub("s", flat(MAX_ENTRIES)), item("last")];
    let out = logged(|| {
        let kept = menu::kept(nested);
        assert_eq!(count(&kept), MAX_ENTRIES);
        assert_eq!(
            kept,
            vec![item("first"), sub("s", flat(MAX_ENTRIES - 2))],
            "the rest of the submenu and what follows it are cut"
        );
    });
    assert!(
        out.contains(&format!("a menu of {} entries", MAX_ENTRIES + 3)),
        "{out}"
    );
}

#[test]
fn a_huge_menu_opens_cut_to_the_bound() {
    let mut d = dock(vec![app("a", AppState::Running)]);
    d.right_press(at(&d, 0), Popup::None);
    let entries = (0..100_000)
        .map(|i| sub(&format!("s{i}"), vec![item("x")]))
        .collect();
    let effects = d.hear(
        Event::Host(HostMessage::Menu {
            key: "a".into(),
            entries,
        }),
        0.0,
    );
    let Some(Effect::OpenMenu { entries, .. }) = effects.first() else {
        panic!("{effects:?}")
    };
    assert_eq!(count(entries), MAX_ENTRIES);
    assert_eq!(entries.len(), MAX_ENTRIES / 2);
}
